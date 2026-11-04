use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cartridge::frontend::Frontend;
use cartridge::input::DeviceInput;
use cartridge::pacing::FramePacer;
use cartridge_gfx::{
    canvas, set_canvas, Canvas, Compositor, FbdevSurface, Rotation, Surface, CANVAS_ENV,
};
use cartridge_power::{baseos_release, trace_first_frame, DevicePlatform};
use cartridge_ui::UndoFace;

const CARD: &str = "/mnt/sdcard";

const MIN_FRAME: Duration = Duration::from_millis(12);

const STEP_TIMEOUT: Duration = Duration::from_millis(12);

const MARGIN: Duration = Duration::from_micros(1500);

struct Pacer {
    last_return: Option<Instant>,
    period: Duration,
    work: Duration,
    works: [Duration; WORK_WINDOW],
    next: usize,
}

const WORK_WINDOW: usize = 32;

impl Pacer {
    fn new() -> Self {
        Pacer {
            last_return: None,
            period: Duration::from_micros(16_760),
            work: Duration::from_millis(4),
            works: [Duration::from_millis(4); WORK_WINDOW],
            next: 0,
        }
    }

    fn wait(&self) {
        let Some(last) = self.last_return else {
            return;
        };
        let delay = self.period.saturating_sub(self.work + MARGIN);
        if let Some(left) = (last + delay).checked_duration_since(Instant::now()) {
            std::thread::sleep(left);
        }
    }

    fn swapped(&mut self, work: Duration, blocked: bool) -> bool {
        let now = Instant::now();
        let mut missed = false;
        if let Some(last) = self.last_return {
            let seen = now - last;
            missed = seen > self.period.mul_f64(1.5);
            if blocked && seen > Duration::from_millis(12) && seen < Duration::from_millis(22) {
                self.period = self.period.mul_f64(0.95) + seen.mul_f64(0.05);
            }
        }
        self.works[self.next] = work;
        self.next = (self.next + 1) % WORK_WINDOW;
        self.work = self.works.iter().copied().max().unwrap_or(work);
        self.last_return = Some(now);
        missed
    }
}

/// Picks the canvas for this panel, held the way BaseOS says it stands, before anything is
/// drawn. CARTRIDGE_CANVAS and CARTRIDGE_ROTATION (degrees counter-clockwise) override what is found.
fn choose_canvas(panel: (u32, u32)) -> Rotation {
    let release = baseos_release();
    let rotation = std::env::var("CARTRIDGE_ROTATION")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .or(release.as_ref().map(|r| r.rotation_ccw))
        .map(Rotation::from_ccw_degrees)
        .unwrap_or_default();
    let upright = rotation.upright(panel);
    if std::env::var_os(CANVAS_ENV).is_none() {
        if let Err(drawn) = set_canvas(Canvas::for_panel(upright.0, upright.1)) {
            eprintln!("cartridge: the canvas was already {drawn:?} before the panel was read");
        }
    }
    let c = canvas();
    eprintln!(
        "cartridge: {} panel {}x{} turned {rotation:?}, canvas {}x{}",
        release
            .as_ref()
            .and_then(|r| r.model.clone().or(r.target.clone()))
            .unwrap_or_else(|| "unknown".into()),
        panel.0,
        panel.1,
        c.w,
        c.h
    );
    rotation
}

/// The boot logo being read off the card.
type Reading = std::thread::JoinHandle<Option<UndoFace>>;

/// Reads the logo the bootloader left lit on the panel, on a thread of its own while the shelf
/// is made, when the canvas is the panel the right way up: drawn over the first frames, it is
/// then where and as big as the bootloader drew it. Turned or scaled, it could not be.
fn read_boot_logo(root: &Path, panel: (u32, u32), rotation: Rotation) -> Option<Reading> {
    let c = canvas();
    if rotation != Rotation::R0 || (c.w, c.h) != panel {
        return None;
    }
    let system = root.join("System");
    std::thread::Builder::new()
        .name("cartridge-logo".into())
        .spawn(move || cartridge::bootlogo::shown(&system, panel))
        .ok()
}

pub fn run() {
    let root = std::env::var_os("CARTRIDGE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(CARD));
    let mut surface = match FbdevSurface::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cartridge: {e}");
            return;
        }
    };
    let rotation = choose_canvas(surface.window_size());
    let logo = read_boot_logo(&root, surface.window_size(), rotation);
    let mut compositor = match Compositor::new(&surface) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("cartridge: {e}");
            return;
        }
    };
    // EGL has the framebuffer open now; the scripts and daemons started from here on get none
    // of it
    cartridge::spawn::keep_files_to_self();
    if let Err(e) = compositor.set_rotation(rotation) {
        eprintln!("cartridge: the panel cannot be turned {rotation:?}, drawing it unturned: {e}");
    }
    let platform = DevicePlatform::new(root.clone());
    eprintln!("cartridge: {}", platform.report());
    platform.trace_boot();
    let mut frontend = Frontend::boot(Box::new(platform));
    frontend.upload_faces(&mut compositor);
    if let Some(logo) = logo.and_then(|reading| reading.join().ok()).flatten() {
        frontend.show_boot_logo(&mut compositor, &logo);
    }
    let mut input = DeviceInput::open(&root);
    let card = root.clone();
    let _ = std::thread::Builder::new()
        .name("cartridge-bootlogo".into())
        .spawn(move || {
            cartridge::bootlogo::refresh(&card);
            cartridge::root::sweep_temps(&card);
        });
    // a game left through the power button, saved: the handheld is powered off, the game still in
    // its slot for the next start
    if std::fs::remove_file(cartridge::handoff::poweroff_file()).is_ok() {
        frontend.begin_power_off();
    }
    let mut drawn = false;
    frontend.drive_emulator();
    let mut pacer = Pacer::new();
    let mut clocked = FramePacer::new(Instant::now());
    let (mut frames, mut missed, mut early) = (0u32, 0u32, 0u32);
    let mut high = frontend.high_refresh();
    eprintln!(
        "cartridge: refresh: {} Hz, the loop paced by {}",
        if high { 120 } else { 60 },
        if high { "its own clock" } else { "the swap" }
    );
    loop {
        // at 120 Hz a swap returns twice a game frame: the loop keeps its own clock there,
        // ticking the game once a period of its own and presenting at the next refresh
        if frontend.high_refresh() != high {
            high = !high;
            eprintln!("cartridge: refresh: now {} Hz", if high { 120 } else { 60 });
            clocked = FramePacer::new(Instant::now());
        }
        let began = if high {
            let deadline = clocked.deadline(frontend.frame_clock(), Instant::now());
            if let Some(left) = deadline.checked_duration_since(Instant::now()) {
                std::thread::sleep(left);
            }
            Instant::now()
        } else {
            pacer.wait();
            Instant::now()
        };
        frontend.advance(&mut input);
        if frontend.restarting() {
            frontend.restart();
        }
        if frontend.repairing() {
            frontend.repair();
        }
        if frontend.powering_off() {
            frontend.poweroff();
            return;
        }
        if !frontend.shutting_down() {
            if let Some((program, file)) = frontend.handed_over() {
                match cartridge::handoff::request(
                    &cartridge::handoff::request_file(),
                    program,
                    file,
                ) {
                    Ok(()) => return,
                    Err(e) => eprintln!("cartridge: handing {program} over: {e}"),
                }
            }
            if let Some(game) = frontend.handoff() {
                match cartridge::handoff::request(&cartridge::handoff::request_file(), "psp", game)
                {
                    Ok(()) => return,
                    Err(e) => eprintln!("cartridge: handing {} over: {e}", game.display()),
                }
            }
        }
        if high {
            let due = clocked.due(frontend.frame_clock(), Instant::now());
            for step in 0..due {
                if step > 0 {
                    frontend.advance(&mut input);
                }
                let clock = frontend.frame_clock();
                let completed = frontend.step_emulator(clock.period, STEP_TIMEOUT);
                clocked.stepped(clock, Instant::now());
                if !completed {
                    break;
                }
            }
        } else {
            frontend.step_emulator(pacer.period, STEP_TIMEOUT);
        }
        frontend.render(&mut compositor, surface.window_size());
        let swap = Instant::now();
        let work = swap - began;
        if let Err(e) = surface.swap() {
            eprintln!("cartridge: {e}");
            return;
        }
        let swap_took = swap.elapsed();
        cartridge::latency::swapped(swap_took.as_secs_f64() * 1000.0);
        let dropped = pacer.swapped(work, swap_took > Duration::from_millis(1));
        if cartridge::latency::tracing() {
            frames += 1;
            missed += u32::from(dropped);
            early += u32::from(swap_took > pacer.period / 2);
            if frames == 600 && high {
                eprintln!(
                    "cartridge: pace: 600 presents at 120 Hz, {:.2} ms a game period, {} game periods missed",
                    frontend.frame_clock().period.as_secs_f64() * 1e3,
                    clocked.dropped
                );
                (frames, missed, early) = (0, 0, 0);
            } else if frames == 600 {
                eprintln!(
                    "cartridge: pace: 600 frames, {missed} missed a latch, {early} drawn early, work {:.1} ms, period {:.2} ms",
                    pacer.work.as_secs_f64() * 1e3,
                    pacer.period.as_secs_f64() * 1e3
                );
                (frames, missed, early) = (0, 0, 0);
            }
        }
        if !drawn {
            drawn = true;
            trace_first_frame();
        }
        if high {
            continue;
        }
        if let Some(left) = MIN_FRAME.checked_sub(began.elapsed()) {
            std::thread::sleep(left);
        }
    }
}
