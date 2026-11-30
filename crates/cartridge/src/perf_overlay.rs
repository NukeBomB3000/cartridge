//! The performance overlay, SELECT+START: a small box in the top left corner, over the game or
//! the menus, saying how many frames a second there are (in a game the core's, elsewhere the
//! frontend's), how busy the CPU is and how fast it runs, and the performance mode the game
//! plays at. It is read twice a second.

use std::path::Path;

use cartridge_ui::kit::palette::Palette;
use cartridge_ui::kit::text::text_face;
use cartridge_ui::{Millis, UndoFace};

/// How often the figures are read.
pub const EVERY_MS: Millis = 500;

/// What the overlay says, line by line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PerfLines(pub Vec<String>);

/// The overlay's counters between two readings.
#[derive(Clone, Debug, Default)]
pub struct PerfMeter {
    at: Option<Millis>,
    frames: u64,
    cpu: Option<(u64, u64)>,
    lines: PerfLines,
}

impl PerfMeter {
    /// The figures read again once `EVERY_MS` has passed since the last reading: `frames` the
    /// count of frames so far, `game` whether they are a core's, `mode` the performance mode
    /// a game plays at (none outside one). True when the lines changed.
    pub fn tick(&mut self, now: Millis, frames: u64, game: bool, mode: Option<&str>) -> bool {
        let Some(at) = self.at else {
            self.at = Some(now);
            self.frames = frames;
            self.cpu = cpu_times();
            if self.lines.0.is_empty() {
                self.lines = PerfLines(vec!["-- FPS".into(), "CPU --".into()]);
                return true;
            }
            return false;
        };
        let dt = now.saturating_sub(at);
        if dt < EVERY_MS {
            return false;
        }
        let fps = frames.saturating_sub(self.frames) as f32 * 1000.0 / dt as f32;
        let cpu = cpu_times();
        let busy = match (self.cpu, cpu) {
            (Some((t0, i0)), Some((t1, i1))) if t1 > t0 => {
                let (dt, di) = (t1 - t0, i1.saturating_sub(i0));
                Some(((dt - di.min(dt)) * 100 / dt) as u32)
            }
            _ => None,
        };
        self.at = Some(now);
        self.frames = frames;
        self.cpu = cpu;
        let mut lines = vec![format!("{fps:.1} FPS{}", if game { "" } else { " UI" })];
        let mut cpu_line = match busy {
            Some(b) => format!("CPU {b}%"),
            None => "CPU --".to_string(),
        };
        if let Some(mhz) = cpu_mhz(Path::new("/sys/devices/system/cpu")) {
            cpu_line.push_str(&format!(" {mhz} MHZ"));
        }
        lines.push(cpu_line);
        if let Some(mode) = mode {
            lines.push(format!("PERF {mode}"));
        }
        let lines = PerfLines(lines);
        let changed = lines != self.lines;
        self.lines = lines;
        changed
    }

    pub fn lines(&self) -> &PerfLines {
        &self.lines
    }
}

/// All the CPUs' time so far and the part of it idle, in ticks, from /proc/stat's first line.
fn cpu_times() -> Option<(u64, u64)> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    parse_cpu_line(stat.lines().next()?)
}

/// `cpu  user nice system idle iowait irq softirq steal ...` as (total, idle and iowait).
pub fn parse_cpu_line(line: &str) -> Option<(u64, u64)> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let n: Vec<u64> = parts.take(8).filter_map(|p| p.parse().ok()).collect();
    if n.len() < 5 {
        return None;
    }
    Some((n.iter().sum(), n[3] + n[4]))
}

/// The fastest any CPU under `dir` runs at now, in MHz: on a chip of two clusters the one the
/// game runs on.
pub fn cpu_mhz(dir: &Path) -> Option<u32> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.strip_prefix("cpu").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .filter_map(|e| std::fs::read_to_string(e.path().join("cpufreq/scaling_cur_freq")).ok())
        .filter_map(|s| s.trim().parse::<u32>().ok())
        .max()
        .map(|khz| khz / 1000)
}

/// How far in from the box's edge its lines stand, in art pixels.
const PAD: u32 = 3;

/// The overlay's box: its lines in cream on the palette's dark colour, a frame line round it.
pub fn perf_face(lines: &PerfLines, pal: &Palette) -> UndoFace {
    let text = text_face(&lines.0.join("\n"), pal.cream);
    let (w, h) = (text.w + 2 * PAD, text.h + 2 * PAD);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let c = if edge { pal.frame } else { pal.dark };
            rgba.extend_from_slice(&[c[0], c[1], c[2], 0xff]);
        }
    }
    let mut face = UndoFace { rgba, w, h };
    crate::screens::lone::over(&mut face, &text, PAD, PAD);
    face
}
