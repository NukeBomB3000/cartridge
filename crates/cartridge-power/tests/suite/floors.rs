use std::fs;
use std::path::Path;

use cartridge_power::{find_devfreq, Floors};
use tempfile::TempDir;

/// A sysfs with the RK3576's GPU, memory controller and display engine.
fn rk3576() -> TempDir {
    let d = TempDir::new().unwrap();
    let dev = |name: &str, steps: &str| {
        let p = d.path().join("class/devfreq").join(name);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("available_frequencies"), steps).unwrap();
        fs::write(p.join("min_freq"), "0").unwrap();
    };
    dev(
        "27800000.gpu",
        "900000000 800000000 700000000 600000000 500000000 400000000 300000000",
    );
    dev("dmc", "528000000 1068000000 1560000000 2112000000");
    dev("27d00000.vop", "500000000 594000000 702000000");
    d
}

fn floor(sysfs: &Path, name: &str) -> String {
    fs::read_to_string(sysfs.join("class/devfreq").join(name).join("min_freq")).unwrap()
}

#[test]
fn the_gpu_and_the_memory_are_found_by_their_names_and_nothing_else() {
    let d = rk3576();
    let (gpu, mem) = find_devfreq(d.path());
    assert_eq!(gpu.unwrap().steps.first(), Some(&300_000_000));
    assert_eq!(mem.unwrap().steps.last(), Some(&2_112_000_000));
}

#[test]
fn each_step_sits_at_its_share_of_each_devices_own_clocks() {
    let d = rk3576();
    let floors = Floors::find(d.path()).unwrap();
    assert_eq!(floors.at(0), (300_000_000, 528_000_000));
    assert_eq!(floors.at(1), (400_000_000, 1_068_000_000));
    assert_eq!(floors.at(2), (600_000_000, 1_560_000_000));
    assert_eq!(floors.at(9), floors.at(2), "past the top, the top");
}

#[test]
fn a_step_is_written_once_and_the_bottom_comes_back_when_cartridge_is_done() {
    let d = rk3576();
    let mut floors = Floors::find(d.path()).unwrap();
    assert_eq!(floor(d.path(), "dmc"), "528000000", "found, it starts at the bottom");
    assert!(floors.set(2));
    assert!(!floors.set(2), "the same step again writes nothing");
    assert_eq!(floor(d.path(), "27800000.gpu"), "600000000");
    assert_eq!(floor(d.path(), "dmc"), "1560000000");
    drop(floors);
    assert_eq!(floor(d.path(), "dmc"), "528000000");
}

#[test]
fn a_handheld_without_either_has_no_floors() {
    assert!(Floors::find(TempDir::new().unwrap().path()).is_none());
}
