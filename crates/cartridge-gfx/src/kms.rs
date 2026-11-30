//! The picture straight onto a DRM/KMS display through GBM, for the handhelds whose GPU driver
//! draws into buffers it hands back (Mali's GBM builds, Mesa) rather than into fb0: the Rockchip
//! ones. libdrm, libgbm and libEGL are opened at run time, as for fbdev, so one binary serves both.
//!
//! Each frame is rendered into the GBM surface's back buffer, locked as the front buffer after the
//! swap, made a framebuffer once and flipped onto the CRTC; the swap returns once the flip is done,
//! so it paces the loop the way fbdev's vsync does.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CString};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;

use libloading::Library;

use crate::fbdev::{open, sym, Egl, Ptr};
use crate::surface::{GfxError, Surface};

/// The DRM card the panel hangs off, unless CARTRIDGE_DRM names another.
const CARD: &str = "/dev/dri/card0";
pub const DRM_ENV: &str = "CARTRIDGE_DRM";

const EGL_NONE: i32 = 0x3038;
const EGL_ALPHA_SIZE: i32 = 0x3021;
const EGL_BLUE_SIZE: i32 = 0x3022;
const EGL_GREEN_SIZE: i32 = 0x3023;
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_NATIVE_VISUAL_ID: i32 = 0x302E;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
const EGL_OPENGL_ES_API: u32 = 0x30A0;
const EGL_WINDOW_BIT: i32 = 0x0004;
const EGL_OPENGL_ES2_BIT: i32 = 0x0004;
const EGL_PLATFORM_GBM_KHR: u32 = 0x31D7;

/// 'XR24', the format the panel scans out and GBM renders into.
const GBM_FORMAT_XRGB8888: u32 = 0x3432_5258;
const GBM_BO_USE_SCANOUT: u32 = 1;
const GBM_BO_USE_RENDERING: u32 = 1 << 2;

const DRM_MODE_CONNECTED: u32 = 1;
const DRM_MODE_TYPE_PREFERRED: u32 = 1 << 3;
const DRM_MODE_PAGE_FLIP_EVENT: u32 = 1;
const DRM_EVENT_FLIP_COMPLETE: u32 = 2;

/// Connector types that are the handheld's own panel, preferred to a cable: LVDS, eDP, DSI, DPI.
const INTERNAL: [u32; 4] = [7, 14, 16, 17];

#[repr(C)]
#[derive(Copy, Clone)]
pub struct ModeInfo {
    clock: u32,
    hdisplay: u16,
    hsync_start: u16,
    hsync_end: u16,
    htotal: u16,
    hskew: u16,
    vdisplay: u16,
    vsync_start: u16,
    vsync_end: u16,
    vtotal: u16,
    vscan: u16,
    vrefresh: u32,
    flags: u32,
    kind: u32,
    name: [c_char; 32],
}

#[repr(C)]
struct Resources {
    count_fbs: c_int,
    fbs: *mut u32,
    count_crtcs: c_int,
    crtcs: *mut u32,
    count_connectors: c_int,
    connectors: *mut u32,
    count_encoders: c_int,
    encoders: *mut u32,
    min_width: u32,
    max_width: u32,
    min_height: u32,
    max_height: u32,
}

#[repr(C)]
struct Connector {
    connector_id: u32,
    encoder_id: u32,
    connector_type: u32,
    connector_type_id: u32,
    connection: u32,
    mm_width: u32,
    mm_height: u32,
    subpixel: u32,
    count_modes: c_int,
    modes: *mut ModeInfo,
    count_props: c_int,
    props: *mut u32,
    prop_values: *mut u64,
    count_encoders: c_int,
    encoders: *mut u32,
}

#[repr(C)]
struct Encoder {
    encoder_id: u32,
    encoder_type: u32,
    crtc_id: u32,
    possible_crtcs: u32,
    possible_clones: u32,
}

#[repr(C)]
struct Crtc {
    crtc_id: u32,
    buffer_id: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    mode_valid: c_int,
    mode: ModeInfo,
    gamma_size: c_int,
}

struct Drm {
    get_resources: unsafe extern "C" fn(c_int) -> *mut Resources,
    free_resources: unsafe extern "C" fn(*mut Resources),
    get_connector: unsafe extern "C" fn(c_int, u32) -> *mut Connector,
    free_connector: unsafe extern "C" fn(*mut Connector),
    get_encoder: unsafe extern "C" fn(c_int, u32) -> *mut Encoder,
    free_encoder: unsafe extern "C" fn(*mut Encoder),
    get_crtc: unsafe extern "C" fn(c_int, u32) -> *mut Crtc,
    free_crtc: unsafe extern "C" fn(*mut Crtc),
    set_crtc: unsafe extern "C" fn(c_int, u32, u32, u32, u32, *const u32, c_int, *const ModeInfo)
        -> c_int,
    add_fb: unsafe extern "C" fn(c_int, u32, u32, u8, u8, u32, u32, *mut u32) -> c_int,
    rm_fb: unsafe extern "C" fn(c_int, u32) -> c_int,
    page_flip: unsafe extern "C" fn(c_int, u32, u32, u32, *mut c_void) -> c_int,
    _lib: Library,
}

impl Drm {
    fn load() -> Result<Self, GfxError> {
        let lib = open("libdrm.so.2").or_else(|_| open("libdrm.so"))?;
        unsafe {
            Ok(Drm {
                get_resources: sym(&lib, "drmModeGetResources")?,
                free_resources: sym(&lib, "drmModeFreeResources")?,
                get_connector: sym(&lib, "drmModeGetConnector")?,
                free_connector: sym(&lib, "drmModeFreeConnector")?,
                get_encoder: sym(&lib, "drmModeGetEncoder")?,
                free_encoder: sym(&lib, "drmModeFreeEncoder")?,
                get_crtc: sym(&lib, "drmModeGetCrtc")?,
                free_crtc: sym(&lib, "drmModeFreeCrtc")?,
                set_crtc: sym(&lib, "drmModeSetCrtc")?,
                add_fb: sym(&lib, "drmModeAddFB")?,
                rm_fb: sym(&lib, "drmModeRmFB")?,
                page_flip: sym(&lib, "drmModePageFlip")?,
                _lib: lib,
            })
        }
    }
}

struct Gbm {
    create_device: unsafe extern "C" fn(c_int) -> Ptr,
    device_destroy: unsafe extern "C" fn(Ptr),
    surface_create: unsafe extern "C" fn(Ptr, u32, u32, u32, u32) -> Ptr,
    surface_destroy: unsafe extern "C" fn(Ptr),
    lock_front_buffer: unsafe extern "C" fn(Ptr) -> Ptr,
    release_buffer: unsafe extern "C" fn(Ptr, Ptr),
    bo_get_handle: unsafe extern "C" fn(Ptr) -> u64,
    bo_get_stride: unsafe extern "C" fn(Ptr) -> u32,
    has_free_buffers: Option<unsafe extern "C" fn(Ptr) -> c_int>,
    _lib: Library,
}

impl Gbm {
    fn load() -> Result<Self, GfxError> {
        let lib = open("libgbm.so.1").or_else(|_| open("libgbm.so"))?;
        unsafe {
            Ok(Gbm {
                create_device: sym(&lib, "gbm_create_device")?,
                device_destroy: sym(&lib, "gbm_device_destroy")?,
                surface_create: sym(&lib, "gbm_surface_create")?,
                surface_destroy: sym(&lib, "gbm_surface_destroy")?,
                lock_front_buffer: sym(&lib, "gbm_surface_lock_front_buffer")?,
                release_buffer: sym(&lib, "gbm_surface_release_buffer")?,
                bo_get_handle: sym(&lib, "gbm_bo_get_handle")?,
                bo_get_stride: sym(&lib, "gbm_bo_get_stride")?,
                has_free_buffers: sym(&lib, "gbm_surface_has_free_buffers").ok(),
                _lib: lib,
            })
        }
    }
}

/// The display a KMS surface drives: its connector, the CRTC feeding it and the mode it runs.
#[derive(Copy, Clone)]
struct Output {
    connector: u32,
    crtc: u32,
    mode: ModeInfo,
}

/// Picks the connected connector, the handheld's own panel before a cable, its preferred mode and
/// a CRTC that can drive it.
fn find_output(drm: &Drm, fd: c_int) -> Result<Output, GfxError> {
    unsafe {
        let res = (drm.get_resources)(fd);
        if res.is_null() {
            return Err(GfxError::Context("drmModeGetResources: not a KMS device".into()));
        }
        let r = &*res;
        let ids = |p: *mut u32, n: c_int| -> Vec<u32> {
            if p.is_null() || n <= 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(p, n as usize).to_vec()
            }
        };
        let connectors = ids(r.connectors, r.count_connectors);
        let crtcs = ids(r.crtcs, r.count_crtcs);
        let mut found: Option<(bool, Output)> = None;
        for id in connectors {
            let c = (drm.get_connector)(fd, id);
            if c.is_null() {
                continue;
            }
            let conn = &*c;
            if conn.connection == DRM_MODE_CONNECTED && conn.count_modes > 0 {
                let modes = std::slice::from_raw_parts(conn.modes, conn.count_modes as usize);
                let mode = modes
                    .iter()
                    .find(|m| m.kind & DRM_MODE_TYPE_PREFERRED != 0)
                    .unwrap_or(&modes[0]);
                let crtc = crtc_for(drm, fd, conn, &crtcs);
                let internal = INTERNAL.contains(&conn.connector_type);
                if let Some(crtc) = crtc {
                    let better = match &found {
                        None => true,
                        Some((was_internal, _)) => internal && !was_internal,
                    };
                    if better {
                        found = Some((
                            internal,
                            Output {
                                connector: id,
                                crtc,
                                mode: *mode,
                            },
                        ));
                    }
                }
            }
            (drm.free_connector)(c);
        }
        (drm.free_resources)(res);
        found
            .map(|(_, o)| o)
            .ok_or_else(|| GfxError::Context("kms: no connected display with a free crtc".into()))
    }
}

unsafe fn crtc_for(drm: &Drm, fd: c_int, conn: &Connector, crtcs: &[u32]) -> Option<u32> {
    if conn.encoder_id != 0 {
        let e = (drm.get_encoder)(fd, conn.encoder_id);
        if !e.is_null() {
            let crtc = (*e).crtc_id;
            (drm.free_encoder)(e);
            if crtc != 0 {
                return Some(crtc);
            }
        }
    }
    let encoders = if conn.encoders.is_null() || conn.count_encoders <= 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(conn.encoders, conn.count_encoders as usize)
    };
    for &id in encoders {
        let e = (drm.get_encoder)(fd, id);
        if e.is_null() {
            continue;
        }
        let possible = (*e).possible_crtcs;
        (drm.free_encoder)(e);
        if let Some((_, &crtc)) = crtcs
            .iter()
            .enumerate()
            .find(|(i, _)| possible & (1 << i) != 0)
        {
            return Some(crtc);
        }
    }
    None
}

pub struct KmsSurface {
    egl: Egl,
    gles: Library,
    drm: Drm,
    gbm: Gbm,
    card: File,
    output: Output,
    /// What the CRTC showed before, put back when the surface goes.
    saved: *mut Crtc,
    device: Ptr,
    gbm_surface: Ptr,
    display: Ptr,
    surface: Ptr,
    context: Ptr,
    /// The framebuffer made for each GBM buffer, by the buffer's address.
    fbs: HashMap<usize, u32>,
    /// The buffer on the panel now, released once the next one is.
    shown: Ptr,
    /// The buffer a flip was asked for and has not landed yet: the panel still shows `shown`.
    queued: Ptr,
    /// The CRTC has been set once; frames after that are flipped.
    lit: bool,
    /// When the last flip landed: the vblank the panel took it on, from the event's timestamp.
    landed: Option<std::time::Instant>,
    trace_last: Option<std::time::Instant>,
    trace_bins: [u32; 11],
    trace_swap: f64,
    trace_n: u32,
}

impl KmsSurface {
    pub fn new() -> Result<Self, GfxError> {
        let path = std::env::var(DRM_ENV).unwrap_or_else(|_| CARD.to_string());
        let card = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| GfxError::Context(format!("{path}: {e}")))?;
        let fd = card.as_raw_fd();
        let drm = Drm::load()?;
        let gbm = Gbm::load()?;
        let egl = Egl::load()?;
        let gles = open("libGLESv2.so.2").or_else(|_| open("libGLESv2.so"))?;
        let output = find_output(&drm, fd)?;
        let (w, h) = (
            u32::from(output.mode.hdisplay),
            u32::from(output.mode.vdisplay),
        );
        unsafe {
            let saved = (drm.get_crtc)(fd, output.crtc);
            let device = (gbm.create_device)(fd);
            if device.is_null() {
                return Err(GfxError::Context("gbm_create_device failed".into()));
            }
            let gbm_surface = (gbm.surface_create)(
                device,
                w,
                h,
                GBM_FORMAT_XRGB8888,
                GBM_BO_USE_SCANOUT | GBM_BO_USE_RENDERING,
            );
            if gbm_surface.is_null() {
                (gbm.device_destroy)(device);
                return Err(GfxError::Context(format!("gbm_surface_create {w}x{h} failed")));
            }
            let display = platform_display(&egl, device);
            if display.is_null() {
                return Err(egl.fail("eglGetDisplay (gbm)"));
            }
            if (egl.initialize)(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return Err(egl.fail("eglInitialize"));
            }
            if (egl.bind_api)(EGL_OPENGL_ES_API) == 0 {
                return Err(egl.fail("eglBindAPI"));
            }
            let config = choose_config(&egl, display)?;
            let surface =
                (egl.create_window_surface)(display, config, gbm_surface, std::ptr::null());
            if surface.is_null() {
                return Err(egl.fail("eglCreateWindowSurface (gbm)"));
            }
            let context_attrs = [EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE];
            let context = (egl.create_context)(
                display,
                config,
                std::ptr::null_mut(),
                context_attrs.as_ptr(),
            );
            if context.is_null() {
                return Err(egl.fail("eglCreateContext"));
            }
            if (egl.make_current)(display, surface, surface, context) == 0 {
                return Err(egl.fail("eglMakeCurrent"));
            }
            eprintln!(
                "cartridge: kms: connector {} on crtc {}, {w}x{h}@{}",
                output.connector, output.crtc, output.mode.vrefresh
            );
            Ok(KmsSurface {
                egl,
                gles,
                drm,
                gbm,
                card,
                output,
                saved,
                device,
                gbm_surface,
                display,
                surface,
                context,
                fbs: HashMap::new(),
                shown: std::ptr::null_mut(),
                queued: std::ptr::null_mut(),
                landed: None,
                lit: false,
                trace_last: None,
                trace_bins: [0; 11],
                trace_swap: 0.0,
                trace_n: 0,
            })
        }
    }

    fn fb_for(&mut self, bo: Ptr) -> Result<u32, GfxError> {
        if let Some(&fb) = self.fbs.get(&(bo as usize)) {
            return Ok(fb);
        }
        let (w, h) = self.window_size();
        let mut fb = 0u32;
        let ok = unsafe {
            let handle = (self.gbm.bo_get_handle)(bo) as u32;
            let stride = (self.gbm.bo_get_stride)(bo);
            (self.drm.add_fb)(self.card.as_raw_fd(), w, h, 24, 32, stride, handle, &mut fb)
        };
        if ok != 0 {
            return Err(GfxError::Context(format!(
                "drmModeAddFB: {}",
                std::io::Error::last_os_error()
            )));
        }
        self.fbs.insert(bo as usize, fb);
        Ok(fb)
    }

    /// Waits for the flip asked for to land, so the buffer before it can be drawn into again.
    fn wait_flip(&mut self) {
        let mut buf = [0u8; 1024];
        loop {
            let n = match self.card.read(&mut buf) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return,
            };
            let mut at = 0;
            while at + 8 <= n {
                let kind = u32::from_ne_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]);
                let len =
                    u32::from_ne_bytes([buf[at + 4], buf[at + 5], buf[at + 6], buf[at + 7]]);
                if kind == DRM_EVENT_FLIP_COMPLETE {
                    if at + 24 <= n {
                        let word = |o: usize| {
                            u32::from_ne_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]])
                        };
                        self.landed = Some(vblank_instant(word(at + 16), word(at + 20)));
                    }
                    return;
                }
                at += (len as usize).max(8);
            }
            if n == 0 {
                return;
            }
        }
    }
}

/// The instant a flip event's timestamp (CLOCK_MONOTONIC, DRM's default) names.
fn vblank_instant(sec: u32, usec: u32) -> std::time::Instant {
    let now = std::time::Instant::now();
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) } != 0 {
        return now;
    }
    let now_ns = ts.tv_sec as i128 * 1_000_000_000 + ts.tv_nsec as i128;
    let then_ns = i128::from(sec) * 1_000_000_000 + i128::from(usec) * 1000;
    match u64::try_from(now_ns - then_ns) {
        // a timestamp from another clock would be far off: the reading's own time then
        Ok(ago) if ago < 1_000_000_000 => now - std::time::Duration::from_nanos(ago),
        _ => now,
    }
}

unsafe fn platform_display(egl: &Egl, device: Ptr) -> Ptr {
    type GetPlatformDisplay = unsafe extern "C" fn(u32, Ptr, *const i32) -> Ptr;
    for name in ["eglGetPlatformDisplayEXT", "eglGetPlatformDisplay"] {
        let Ok(c) = CString::new(name) else { continue };
        let f = (egl.get_proc_address)(c.as_ptr());
        if !f.is_null() {
            let f: GetPlatformDisplay = std::mem::transmute(f);
            let d = f(EGL_PLATFORM_GBM_KHR, device, std::ptr::null());
            if !d.is_null() {
                return d;
            }
        }
    }
    (egl.get_display)(device)
}

/// An ES2 window config whose native visual is the GBM surface's format, or else the first one.
unsafe fn choose_config(egl: &Egl, display: Ptr) -> Result<Ptr, GfxError> {
    let attrs = [
        EGL_SURFACE_TYPE,
        EGL_WINDOW_BIT,
        EGL_RED_SIZE,
        8,
        EGL_GREEN_SIZE,
        8,
        EGL_BLUE_SIZE,
        8,
        EGL_ALPHA_SIZE,
        0,
        EGL_RENDERABLE_TYPE,
        EGL_OPENGL_ES2_BIT,
        EGL_NONE,
    ];
    let mut configs = [std::ptr::null_mut::<c_void>(); 64];
    let mut found = 0;
    if (egl.choose_config)(display, attrs.as_ptr(), configs.as_mut_ptr(), 64, &mut found) == 0 {
        return Err(egl.fail("eglChooseConfig"));
    }
    let configs = &configs[..found.max(0) as usize];
    let matching = configs.iter().copied().find(|&c| {
        let mut id = 0;
        (egl.get_config_attrib)(display, c, EGL_NATIVE_VISUAL_ID, &mut id) != 0
            && id as u32 == GBM_FORMAT_XRGB8888
    });
    matching
        .or_else(|| configs.first().copied())
        .ok_or_else(|| GfxError::Context("eglChooseConfig: no es2 window config".into()))
}

impl KmsSurface {
    /// The panel's refresh period, from the mode it is driven in: the flips land on it, and a
    /// period learnt from how long a swap took would, with the flips pipelined, learn itself.
    /// When the panel took the last flip that landed.
    pub fn last_vblank(&self) -> Option<std::time::Instant> {
        self.landed
    }

    pub fn refresh_period(&self) -> Option<std::time::Duration> {
        let m = &self.output.mode;
        let dots = u64::from(m.htotal) * u64::from(m.vtotal);
        (m.clock > 0 && dots > 0)
            .then(|| std::time::Duration::from_nanos(dots * 1_000_000 / u64::from(m.clock)))
    }
}

impl Surface for KmsSurface {
    fn make_current(&mut self) -> Result<(), GfxError> {
        let ok = unsafe {
            (self.egl.make_current)(self.display, self.surface, self.surface, self.context)
        };
        match ok {
            0 => Err(self.egl.fail("eglMakeCurrent")),
            _ => Ok(()),
        }
    }

    fn window_size(&self) -> (u32, u32) {
        (
            u32::from(self.output.mode.hdisplay),
            u32::from(self.output.mode.vdisplay),
        )
    }

    fn swap(&mut self) -> Result<(), GfxError> {
        let t0 = std::time::Instant::now();
        let r = self.swap_inner(t0);
        if std::env::var_os("CARTRIDGE_TRACE").is_some() {
            // the time from one swap's return to the next, in 4 ms bins, every 300 presents
            let now = std::time::Instant::now();
            if let Some(last) = self.trace_last {
                let ms = now.duration_since(last).as_secs_f64() * 1000.0;
                let bin = ((ms / 4.0) as usize).min(self.trace_bins.len() - 1);
                self.trace_bins[bin] += 1;
                self.trace_swap += t0.elapsed().as_secs_f64() * 1000.0;
                self.trace_n += 1;
                if self.trace_n == 300 {
                    eprintln!(
                        "cartridge: kms: present intervals 0-4-8-12-16-20-24-28-32-36-40+ ms {:?}, {:.1} ms in swap",
                        self.trace_bins,
                        self.trace_swap / 300.0
                    );
                    self.trace_bins = [0; 11];
                    self.trace_swap = 0.0;
                    self.trace_n = 0;
                }
            }
            self.trace_last = Some(now);
        }
        r
    }

    fn proc_address(&self, name: &str) -> *const c_void {
        self.proc_address_inner(name)
    }
}

impl KmsSurface {
    fn swap_inner(&mut self, t0: std::time::Instant) -> Result<(), GfxError> {
        // a GBM surface with no buffer left to draw into would stall the swap: the flip asked
        // for last frame lands first, giving the one it replaces back
        let starved = self
            .gbm
            .has_free_buffers
            .is_some_and(|f| unsafe { f(self.gbm_surface) } == 0);
        if starved {
            self.land_flip();
        }
        if unsafe { (self.egl.swap_buffers)(self.display, self.surface) } == 0 {
            return Err(self.egl.fail("eglSwapBuffers"));
        }
        let bo = unsafe { (self.gbm.lock_front_buffer)(self.gbm_surface) };
        if bo.is_null() {
            return Err(GfxError::Context("gbm_surface_lock_front_buffer failed".into()));
        }
        let fb = self.fb_for(bo)?;
        // the flip before this one lands before this one is asked for: the frame was drawn while
        // it was on its way, rather than after it, so drawing gets the whole frame
        self.land_flip();
        let swapped = t0.elapsed().as_millis();
        let fd = self.card.as_raw_fd();
        let Output {
            connector,
            crtc,
            mode,
        } = self.output;
        let flipped = self.lit
            && unsafe {
                (self.drm.page_flip)(fd, crtc, fb, DRM_MODE_PAGE_FLIP_EVENT, std::ptr::null_mut())
            } == 0;
        if flipped {
            self.queued = bo;
            return Ok(());
        }
        if self.lit {
            eprintln!(
                "cartridge: kms: page flip refused ({}) after {swapped} ms, setting the crtc",
                std::io::Error::last_os_error()
            );
        }
        let set = unsafe { (self.drm.set_crtc)(fd, crtc, fb, 0, 0, &connector, 1, &mode) };
        if set != 0 {
            unsafe { (self.gbm.release_buffer)(self.gbm_surface, bo) };
            return Err(GfxError::Context(format!(
                "drmModeSetCrtc: {}",
                std::io::Error::last_os_error()
            )));
        }
        self.lit = true;
        if !self.shown.is_null() {
            unsafe { (self.gbm.release_buffer)(self.gbm_surface, self.shown) };
        }
        self.shown = bo;
        Ok(())
    }

    /// Waits for the flip asked for, if there is one, and gives back the buffer it replaced.
    fn land_flip(&mut self) {
        if self.queued.is_null() {
            return;
        }
        self.wait_flip();
        if !self.shown.is_null() {
            unsafe { (self.gbm.release_buffer)(self.gbm_surface, self.shown) };
        }
        self.shown = std::mem::replace(&mut self.queued, std::ptr::null_mut());
    }

    fn proc_address_inner(&self, name: &str) -> *const c_void {
        let Ok(c) = CString::new(name) else {
            return std::ptr::null();
        };
        let exported = unsafe { self.gles.get::<unsafe extern "C" fn()>(name.as_bytes()) };
        match exported {
            Ok(f) => *f as *const c_void,
            Err(_) => unsafe { (self.egl.get_proc_address)(c.as_ptr()) },
        }
    }
}

impl Drop for KmsSurface {
    fn drop(&mut self) {
        self.land_flip();
        let fd = self.card.as_raw_fd();
        unsafe {
            if !self.saved.is_null() {
                let s = &*self.saved;
                let connector = self.output.connector;
                if s.mode_valid != 0 {
                    (self.drm.set_crtc)(fd, s.crtc_id, s.buffer_id, s.x, s.y, &connector, 1, &s.mode);
                }
                (self.drm.free_crtc)(self.saved);
            }
            (self.egl.make_current)(
                self.display,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            (self.egl.terminate)(self.display);
            for &fb in self.fbs.values() {
                (self.drm.rm_fb)(fd, fb);
            }
            (self.gbm.surface_destroy)(self.gbm_surface);
            (self.gbm.device_destroy)(self.device);
        }
    }
}
