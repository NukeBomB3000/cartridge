use std::sync::OnceLock;

/// The size everything is laid out and composed at, before the one blit to the panel. A device
/// gets the canvas its panel is shaped like, chosen once at boot.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Canvas {
    pub w: u32,
    pub h: u32,
}

impl Canvas {
    /// The RG SP, RG34XX and RG34XX SP.
    pub const WIDE: Canvas = Canvas { w: 720, h: 480 };
    /// The RG35XX family, the RG40XX H and V, and the RG28XX turned on its side.
    pub const FOUR_THREE: Canvas = Canvas { w: 640, h: 480 };
    /// The RG CubeXX.
    pub const SQUARE: Canvas = Canvas { w: 720, h: 720 };
    /// A 16:9 monitor on HDMI: half of 1080p, which the display engine doubles exactly.
    pub const MONITOR: Canvas = Canvas { w: 960, h: 540 };
    pub const ALL: [Canvas; 4] = [
        Canvas::WIDE,
        Canvas::FOUR_THREE,
        Canvas::SQUARE,
        Canvas::MONITOR,
    ];

    /// The tallest canvas is laid out at; a taller panel draws a whole fraction of itself.
    pub const MAX_H: u32 = 720;
    /// The widest canvas, past which a panel draws a whole fraction of itself too.
    pub const MAX_W: u32 = 1280;

    /// A canvas from `WxH`, such as `640x480`: any size from 320x240 up to the largest one.
    pub fn parse(s: &str) -> Option<Canvas> {
        let (w, h) = s.trim().split_once(['x', 'X'])?;
        let c = Canvas {
            w: w.trim().parse().ok()?,
            h: h.trim().parse().ok()?,
        };
        ((320..=1920).contains(&c.w) && (240..=1080).contains(&c.h)).then_some(c)
    }

    /// The canvas for a panel of `w` by `h`, held the way it is read: the panel itself, or for
    /// one taller than 720 or wider than 1280 the largest whole fraction of it under both, so
    /// the canvas goes onto the panel at a whole scale and fills it. The GKD 350H Ultra's
    /// 1600x1440 draws 800x720, a 1920x1152 one 960x576, 1080p the 960x540 of a monitor.
    pub fn for_panel(w: u32, h: u32) -> Canvas {
        if w == 0 || h == 0 {
            return Canvas::SQUARE;
        }
        let s = h.div_ceil(Canvas::MAX_H).max(w.div_ceil(Canvas::MAX_W)).max(1);
        // even sides, so a picture centred on it lands on whole pixels
        Canvas {
            w: (w / s) & !1,
            h: (h / s) & !1,
        }
        .max_small()
    }

    /// At least 320x240, the smallest canvas the shelf lays out at.
    fn max_small(self) -> Canvas {
        Canvas {
            w: self.w.max(320),
            h: self.h.max(240),
        }
    }

    /// How many panel pixels to a canvas pixel the composite is drawn at for a panel of
    /// `w` by `h`, held the way it is read: the whole scale the canvas goes onto it at, so the
    /// game, its screen look and every edge are drawn at the panel's own pixels and only the
    /// layout is the canvas's.
    pub fn density_for(self, w: u32, h: u32) -> u32 {
        (w / self.w.max(1)).min(h / self.h.max(1)).clamp(1, MAX_DENSITY)
    }
}

/// The most panel pixels to a canvas pixel: past 3 the composite would cost more than it shows.
pub const MAX_DENSITY: u32 = 3;

pub const CANVAS_ENV: &str = "CARTRIDGE_CANVAS";

static CANVAS: OnceLock<Canvas> = OnceLock::new();

/// The canvas this process draws at. Unless the device set one at boot it is `CARTRIDGE_CANVAS`,
/// or the wide canvas the RG SP was first drawn on.
pub fn canvas() -> Canvas {
    *CANVAS.get_or_init(|| {
        std::env::var(CANVAS_ENV)
            .ok()
            .and_then(|v| Canvas::parse(&v))
            .unwrap_or(Canvas::WIDE)
    })
}

/// Fixes the canvas for the rest of the process. It can only be set before anything has
/// drawn: once it has been read, asking for a different one returns the canvas in use.
pub fn set_canvas(c: Canvas) -> Result<(), Canvas> {
    match CANVAS.set(c) {
        Ok(()) => Ok(()),
        Err(_) if canvas() == c => Ok(()),
        Err(_) => Err(canvas()),
    }
}

pub const DENSITY_ENV: &str = "CARTRIDGE_DENSITY";

static DENSITY: OnceLock<u32> = OnceLock::new();

/// Panel pixels to a canvas pixel the composite is drawn at: 1 unless the device set one at
/// boot, or `CARTRIDGE_DENSITY`. Everything is laid out in canvas pixels whatever it is.
pub fn density() -> u32 {
    *DENSITY.get_or_init(|| {
        std::env::var(DENSITY_ENV)
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(1u32)
            .clamp(1, MAX_DENSITY)
    })
}

/// Fixes the density for the rest of the process, as `set_canvas` the canvas.
pub fn set_density(k: u32) -> Result<(), u32> {
    let k = k.clamp(1, MAX_DENSITY);
    match DENSITY.set(k) {
        Ok(()) => Ok(()),
        Err(_) if density() == k => Ok(()),
        Err(_) => Err(density()),
    }
}

/// The composite's width in its own pixels: the canvas's at the density.
pub fn px_w() -> u32 {
    canvas().w * density()
}

/// The composite's height in its own pixels.
pub fn px_h() -> u32 {
    canvas().h * density()
}

pub fn out_w() -> u32 {
    canvas().w
}

pub fn out_h() -> u32 {
    canvas().h
}
