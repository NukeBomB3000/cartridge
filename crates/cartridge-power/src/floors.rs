//! The floors of the GPU's and the memory's clocks, set to the step each system needs.
//!
//! The kernel's governors clock a device by how busy it was over the last tenth of a second.
//! A frame is a chain, though: the core, the upload, the GPU's draw, the flip, one after the
//! other, each slower at a lower clock, and the chain misses the panel's refresh with the GPU
//! and the memory a fifth busy, where neither governor clocks up (the RK3576's Mali at 300 MHz
//! and its memory at 528 MHz drew GBA at 45 fps telling them 7 %). So each system has a floor
//! under them, measured once, as each has a CPU cap: the governors still clock above it as
//! they would. A floor is changed only as a game starts or ends, as each step of the memory's
//! clock stalls it a moment.

use std::fs;
use std::path::{Path, PathBuf};

/// Where each step's floors sit on each device's own clocks, as a share of the way from its
/// lowest to its highest: on the RK3576 300/528, 400/1068 and 600/1560 MHz.
const STEPS: [f32; 3] = [0.0, 1.0 / 6.0, 0.5];

/// The highest step.
pub const FLOOR_TOP: u8 = (STEPS.len() - 1) as u8;


/// One devfreq device: its folder and its clocks, lowest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Devfreq {
    pub path: PathBuf,
    pub steps: Vec<u64>,
}

impl Devfreq {
    fn read(path: PathBuf) -> Option<Devfreq> {
        let mut steps: Vec<u64> = fs::read_to_string(path.join("available_frequencies"))
            .ok()?
            .split_whitespace()
            .filter_map(|s| s.parse().ok())
            .collect();
        steps.sort_unstable();
        steps.dedup();
        (steps.len() > 1).then_some(Devfreq { path, steps })
    }

    /// The clock at `share` of the way up, rounded to its nearest step.
    fn at(&self, share: f32) -> u64 {
        let last = self.steps.len() - 1;
        self.steps[((share * last as f32).round() as usize).min(last)]
    }

    fn set_floor(&self, hz: u64) {
        if let Err(e) = fs::write(self.path.join("min_freq"), hz.to_string()) {
            eprintln!("cartridge: floors: {} to {hz}: {e}", self.path.display());
        }
    }
}

/// The GPU and the memory found under `sysfs`: devfreq devices named for the GPU (`*.gpu`)
/// and for the memory controller (`dmc`).
pub fn find_devfreq(sysfs: &Path) -> (Option<Devfreq>, Option<Devfreq>) {
    let mut gpu = None;
    let mut mem = None;
    let Ok(dir) = fs::read_dir(sysfs.join("class/devfreq")) else {
        return (None, None);
    };
    let mut paths: Vec<PathBuf> = dir.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        if gpu.is_none() && name.ends_with("gpu") {
            gpu = Devfreq::read(path);
        } else if mem.is_none() && name == "dmc" {
            mem = Devfreq::read(path);
        }
    }
    (gpu, mem)
}

/// The GPU's and the memory's floors.
pub struct Floors {
    gpu: Option<Devfreq>,
    mem: Option<Devfreq>,
    step: u8,
}

impl Floors {
    /// The handheld's GPU and memory, where it has either, their floors at the bottom.
    pub fn find(sysfs: &Path) -> Option<Floors> {
        let (gpu, mem) = find_devfreq(sysfs);
        if gpu.is_none() && mem.is_none() {
            return None;
        }
        let floors = Floors { gpu, mem, step: 0 };
        floors.apply();
        Some(floors)
    }

    /// The floors at `step`, GPU and memory, in Hz (0 for a device there is not).
    pub fn at(&self, step: u8) -> (u64, u64) {
        let share = STEPS[usize::from(step.min(FLOOR_TOP))];
        let of = |d: &Option<Devfreq>| d.as_ref().map_or(0, |d| d.at(share));
        (of(&self.gpu), of(&self.mem))
    }

    fn apply(&self) {
        let (g, m) = self.at(self.step);
        if let Some(d) = &self.gpu {
            d.set_floor(g);
        }
        if let Some(d) = &self.mem {
            d.set_floor(m);
        }
    }

    /// The floors at `step`; says whether they moved.
    pub fn set(&mut self, step: u8) -> bool {
        let step = step.min(FLOOR_TOP);
        if step == self.step {
            return false;
        }
        self.step = step;
        self.apply();
        true
    }
}

impl Drop for Floors {
    /// The floors back at the bottom for whatever runs after cartridge.
    fn drop(&mut self) {
        self.step = 0;
        self.apply();
    }
}
