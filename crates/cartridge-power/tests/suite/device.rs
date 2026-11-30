use std::fs;
use std::path::{Path, PathBuf};

use cartridge_power::{
    backlight_value, motor_change, motor_pin, rumble_node, Battery, Charge, DevicePlatform,
    LedState, Platform,
};
use tempfile::TempDir;

fn sysfs_with(max_brightness: &str, capacity: &str, status: Option<&str>) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    let bl = d.path().join("class/backlight/backlight-lcd0");
    fs::create_dir_all(&bl).unwrap();
    fs::write(bl.join("max_brightness"), format!("{max_brightness}\n")).unwrap();
    fs::write(bl.join("brightness"), "5\n").unwrap();
    let supply = d.path().join("class/power_supply");
    fs::create_dir_all(supply.join("axp2202-usb")).unwrap();
    fs::write(supply.join("axp2202-usb/type"), "USB\n").unwrap();
    fs::create_dir_all(supply.join("axp2202-battery")).unwrap();
    fs::write(supply.join("axp2202-battery/type"), "Battery\n").unwrap();
    fs::write(
        supply.join("axp2202-battery/capacity"),
        format!("{capacity}\n"),
    )
    .unwrap();
    if let Some(s) = status {
        fs::write(supply.join("axp2202-battery/status"), format!("{s}\n")).unwrap();
    }
    d
}

fn sysfs(max_brightness: &str, capacity: &str) -> TempDir {
    sysfs_with(max_brightness, capacity, Some("Discharging"))
}

fn charge_of(status: Option<&str>) -> Charge {
    platform(&sysfs_with("255", "87", status)).charge()
}

fn brightness(d: &TempDir) -> u32 {
    let text = fs::read_to_string(
        d.path()
            .join("class/backlight/backlight-lcd0")
            .join("brightness"),
    )
    .unwrap();
    text.trim().parse().unwrap()
}

fn platform(d: &TempDir) -> DevicePlatform {
    DevicePlatform::probe(d.path(), PathBuf::from("/mnt/sdcard"), None)
}

#[test]
fn the_backlight_steps_span_whatever_range_the_kernel_reports() {
    let d = sysfs("255", "87");
    let mut p = platform(&d);
    p.set_backlight(20);
    assert_eq!(brightness(&d), 255);
    p.set_backlight(14);
    let mid = brightness(&d);
    assert!(
        (110..=160).contains(&mid),
        "step 14 of 20 wrote {mid} of 255"
    );
}

#[test]
fn step_zero_is_dim_but_lit_and_only_the_lid_turns_it_off() {
    let d = sysfs("255", "87");
    let mut p = platform(&d);
    p.set_backlight(0);
    let floor = brightness(&d);
    assert!((1..=10).contains(&floor), "step 0 wrote {floor}");
    p.backlight_off();
    assert_eq!(brightness(&d), 0);
}

#[test]
fn every_step_is_brighter_than_the_one_below_it() {
    let values: Vec<u32> = (0..=20).map(|s| backlight_value(s, 255)).collect();
    assert!(values.windows(2).all(|w| w[0] < w[1]), "{values:?}");
}

#[test]
fn the_battery_is_found_past_the_supplies_that_are_not_one() {
    let d = sysfs("255", "87");
    assert_eq!(platform(&d).battery().map(|b| b.percent), Some(87));
}

#[test]
fn a_gauge_that_reads_as_nonsense_is_no_reading_rather_than_zero() {
    let d = sysfs("255", "not a number");
    assert!(platform(&d).battery().is_none());
}

#[test]
fn a_tree_with_neither_a_panel_nor_a_gauge_still_boots() {
    let d = tempfile::tempdir().unwrap();
    let mut p = platform(&d);
    p.set_backlight(9);
    assert!(p.battery().is_none());
}

#[test]
fn the_three_states_the_kernel_names_are_taken_at_face_value() {
    assert_eq!(charge_of(Some("Charging")), Charge::Charging);
    assert_eq!(charge_of(Some("Discharging")), Charge::Discharging);
    assert_eq!(charge_of(Some("Full")), Charge::Full);
}

#[test]
fn everything_else_is_unknown_rather_than_a_guess() {
    assert_eq!(charge_of(Some("Not charging")), Charge::Unknown);
    assert_eq!(charge_of(Some("Unknown")), Charge::Unknown);
    assert_eq!(charge_of(Some("")), Charge::Unknown);
    assert_eq!(charge_of(None), Charge::Unknown);
}

#[test]
fn the_gauge_and_the_charge_state_come_back_together() {
    let d = sysfs_with("255", "87", Some("Charging"));
    assert_eq!(
        platform(&d).battery(),
        Some(Battery {
            percent: 87,
            charge: Charge::Charging,
        })
    );
}

#[test]
fn a_tree_with_no_gauge_reads_as_unknown_rather_than_absent() {
    let d = tempfile::tempdir().unwrap();
    let p = platform(&d);
    assert_eq!(p.battery(), None);
    assert_eq!(p.charge(), Charge::Unknown);
}

#[test]
fn the_probe_reports_what_it_found() {
    let report = platform(&sysfs("255", "87")).report();
    assert!(report.contains("backlight-lcd0"), "{report}");
    assert!(report.contains("255"), "the range was left out: {report}");
    assert!(report.contains("axp2202-battery"), "{report}");
}

#[test]
fn a_probe_that_found_nothing_says_so_rather_than_saying_nothing() {
    let d = tempfile::tempdir().unwrap();
    let report = DevicePlatform::probe(d.path(), PathBuf::from("/mnt/sdcard"), None).report();
    assert!(report.contains("no backlight"), "{report}");
    assert!(report.contains("no battery"), "{report}");
    assert!(report.contains("no rtc"), "{report}");
    assert!(report.contains("no motor"), "{report}");
}

#[test]
fn the_report_says_whether_there_is_an_rtc() {
    let d = sysfs("255", "87");
    fs::create_dir_all(d.path().join("class/rtc/rtc0")).unwrap();
    assert!(platform(&d).report().contains("rtc0"));
}

fn dispdbg_tree() -> TempDir {
    let d = tempfile::tempdir().unwrap();
    let dbg = d.path().join("kernel/debug/dispdbg");
    fs::create_dir_all(&dbg).unwrap();
    for f in ["name", "command", "param", "start"] {
        fs::write(dbg.join(f), "").unwrap();
    }
    d
}

fn dispdbg(d: &TempDir, file: &str) -> String {
    fs::read_to_string(d.path().join("kernel/debug/dispdbg").join(file))
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn a_tree_with_no_backlight_class_drives_the_panel_through_dispdbg() {
    let d = dispdbg_tree();
    let mut p = DevicePlatform::probe(d.path(), PathBuf::from("/mnt/sdcard"), None);
    p.set_backlight(20);
    assert_eq!(dispdbg(&d, "name"), "lcd0");
    assert_eq!(dispdbg(&d, "command"), "setbl");
    assert_eq!(
        dispdbg(&d, "param"),
        "255",
        "top step is not full brightness"
    );
    assert_eq!(dispdbg(&d, "start"), "1", "the write was never committed");
    p.backlight_off();
    assert_eq!(dispdbg(&d, "param"), "0", "off has to be dark");
}

#[test]
fn a_backlight_class_still_wins_over_dispdbg() {
    let d = sysfs("255", "87");
    let dbg = d.path().join("kernel/debug/dispdbg");
    fs::create_dir_all(&dbg).unwrap();
    fs::write(dbg.join("param"), "").unwrap();
    platform(&d).set_backlight(20);
    assert_eq!(brightness(&d), 255);
    assert_eq!(dispdbg(&d, "param"), "", "dispdbg was written to as well");
}

#[test]
fn the_motor_is_found_by_capability_rather_than_by_position() {
    let d = tempfile::tempdir().unwrap();
    for (node, ff) in [("event0", "0"), ("event1", "107030000 0"), ("event2", "0")] {
        let caps = d
            .path()
            .join("class/input")
            .join(node)
            .join("device/capabilities");
        fs::create_dir_all(&caps).unwrap();
        fs::write(caps.join("ff"), format!("{ff}\n")).unwrap();
    }
    assert_eq!(rumble_node(d.path()).as_deref(), Some("event1"));
}

#[test]
fn a_tree_with_no_force_feedback_has_no_motor() {
    let d = tempfile::tempdir().unwrap();
    let caps = d.path().join("class/input/event0/device/capabilities");
    fs::create_dir_all(&caps).unwrap();
    fs::write(caps.join("ff"), "20000 0\n").unwrap();
    assert!(rumble_node(d.path()).is_none());
}

fn with_motor_pin(d: &TempDir) -> std::path::PathBuf {
    let psy = d.path().join("class/power_supply/axp2202-battery");
    fs::create_dir_all(&psy).unwrap();
    fs::write(psy.join("moto"), "0\n").unwrap();
    psy.join("moto")
}

#[test]
fn without_force_feedback_the_pmic_motor_pin_rumbles() {
    let d = sysfs("255", "80");
    let pin = with_motor_pin(&d);
    assert_eq!(motor_pin(d.path()), Some(pin.clone()));
    let mut p = platform(&d);
    assert!(p.report().contains("moto"), "{}", p.report());
    // the motor is driven from its own thread, so the pin is read until it comes round
    p.set_rumble(u16::MAX);
    assert_eq!(pin_comes_to(&pin, "1"), "1");
    p.set_rumble(0);
    assert_eq!(pin_comes_to(&pin, "0"), "0");
}

/// The pin's value once it reads `want`, or what it reads after half a second.
fn pin_comes_to(pin: &std::path::Path, want: &str) -> String {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(500);
    loop {
        let now = fs::read_to_string(pin).unwrap().trim().to_string();
        if now == want || std::time::Instant::now() > end {
            return now;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_motor_left_running_is_stopped_when_cartridge_lets_go_of_it() {
    let d = sysfs("255", "80");
    let pin = with_motor_pin(&d);
    let mut p = platform(&d);
    p.set_rumble(u16::MAX);
    assert_eq!(pin_comes_to(&pin, "1"), "1");
    drop(p);
    assert_eq!(pin_comes_to(&pin, "0"), "0");
}

#[test]
fn only_the_edge_between_still_and_moving_reaches_the_motor() {
    assert_eq!(motor_change(0, false), None);
    assert_eq!(motor_change(1, false), Some(true));
    assert_eq!(motor_change(65_535, true), None);
    assert_eq!(motor_change(1, true), None);
    assert_eq!(motor_change(0, true), Some(false));
}

fn leds(d: &TempDir, name: &str, attrs: &[(&str, &str)]) {
    let led = d.path().join("class/leds").join(name);
    fs::create_dir_all(&led).unwrap();
    for (k, v) in attrs {
        fs::write(led.join(k), format!("{v}\n")).unwrap();
    }
}

fn read(d: &TempDir, path: &str) -> String {
    fs::read_to_string(d.path().join("class/leds").join(path))
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn a_multicolour_led_gets_a_colour_per_state() {
    let d = sysfs("255", "87");
    leds(
        &d,
        "power",
        &[("multi_intensity", "0 0 0"), ("brightness", "0")],
    );
    let mut p = platform(&d);
    p.set_led(LedState::Charging);
    let amber = read(&d, "power/multi_intensity");
    p.set_led(LedState::Low);
    let red = read(&d, "power/multi_intensity");
    p.set_led(LedState::Running);
    let green = read(&d, "power/multi_intensity");
    assert_ne!(amber, red);
    assert_ne!(red, green);
    assert_ne!(amber, green);
}

#[test]
fn a_mono_led_is_on_except_when_the_battery_is_low() {
    let d = sysfs("255", "87");
    leds(
        &d,
        "power",
        &[("brightness", "0"), ("max_brightness", "255")],
    );
    let mut p = platform(&d);
    p.set_led(LedState::Running);
    assert_eq!(read(&d, "power/brightness"), "255");
    p.set_led(LedState::Charging);
    assert_eq!(read(&d, "power/brightness"), "255");
    p.set_led(LedState::Low);
    assert_eq!(read(&d, "power/brightness"), "0");
}

#[test]
fn a_tree_with_no_led_is_a_silent_no_op() {
    let d = sysfs("255", "87");
    let mut p = platform(&d);
    p.set_led(LedState::Charging);
    p.set_led(LedState::Low);
    assert!(!d.path().join("class/leds").exists());
}

#[test]
fn relinking_adb_rebinds_the_gadget_to_the_controller() {
    let d = tempfile::tempdir().unwrap();
    let udc = d.path().join("class/udc/5100000.udc-controller");
    fs::create_dir_all(&udc).unwrap();
    let gadget = d.path().join("kernel/config/usb_gadget/g1");
    fs::create_dir_all(&gadget).unwrap();
    fs::write(gadget.join("UDC"), "\n").unwrap();

    let mut p = DevicePlatform::probe(d.path(), PathBuf::from("/mnt/sdcard"), None);
    assert!(
        p.relink_adb(),
        "the gadget and a controller were both there"
    );
    assert_eq!(
        fs::read_to_string(gadget.join("UDC")).unwrap().trim(),
        "5100000.udc-controller"
    );
}

#[test]
fn relinking_adb_without_a_gadget_does_nothing() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir_all(d.path().join("class/udc/5100000.udc-controller")).unwrap();
    let mut p = DevicePlatform::probe(d.path(), PathBuf::from("/mnt/sdcard"), None);
    assert!(!p.relink_adb());
}

fn with_jack(d: &TempDir, level: &str) {
    let dir = d.path().join("kernel/debug");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("gpio"),
        format!(
            "gpiochip0: GPIOs 0-31, parent: platform/pio, pio:\n gpio-259 (                    |Headphone detection ) in  {level}    \n gpio-260 (                    |usb_id_det          ) in  lo    \n"
        ),
    )
    .unwrap();
}

#[test]
fn headphones_follow_the_detection_pin() {
    let d = sysfs("255", "87");
    assert!(!platform(&d).headphones(), "no gpio file reads as speaker");
    with_jack(&d, "hi");
    assert!(platform(&d).headphones());
    with_jack(&d, "lo");
    assert!(!platform(&d).headphones());
}

const MOUNTS: &str = "\
/dev/root / ext4 rw,relatime 0 0
tmpfs /tmp tmpfs rw,nosuid 0 0
/dev/mmcblk0p7 /mnt/sdcard vfat ro,noatime,errors=remount-ro 0 0
/dev/mmcblk1p1 /mnt/sdcard/sub exfat rw,noatime 0 0
";

#[test]
fn the_card_reads_read_only_by_the_deepest_mount_it_lies_under() {
    use cartridge_power::read_only_in;
    assert!(read_only_in(MOUNTS, Path::new("/mnt/sdcard")));
    assert!(read_only_in(MOUNTS, Path::new("/mnt/sdcard/Saves")));
    assert!(!read_only_in(MOUNTS, Path::new("/mnt/sdcard/sub/Saves")));
    assert!(!read_only_in(MOUNTS, Path::new("/tmp")));
}

#[test]
fn the_card_to_repair_is_the_block_device_it_lies_on() {
    use cartridge_power::{card_mount_in, CardMount};
    assert_eq!(
        card_mount_in(MOUNTS, Path::new("/mnt/sdcard")),
        Some(CardMount {
            device: "/dev/mmcblk0p7".into(),
            point: "/mnt/sdcard".into(),
            fs: "vfat".into(),
        })
    );
    assert_eq!(
        card_mount_in(MOUNTS, Path::new("/tmp")),
        None,
        "tmpfs is no card"
    );
}

#[test]
fn a_repair_result_is_told_once() {
    use cartridge_power::{take_repair_result, RepairResult};
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("cartridge-repair.result");
    for (text, want) in [
        ("repaired\n", RepairResult::Repaired),
        ("clean\n", RepairResult::Clean),
        ("busy\n", RepairResult::Failed),
    ] {
        std::fs::write(&file, text).unwrap();
        assert_eq!(take_repair_result(&file), Some(want));
        assert_eq!(take_repair_result(&file), None, "told twice");
    }
}

#[test]
fn the_repair_is_staged_off_the_card_with_its_exfat_checker() {
    use cartridge_power::stage_repair;
    let d = tempfile::tempdir().unwrap();
    let system = d.path().join("card/System");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::write(system.join("repair.sh"), "#!/bin/sh\n").unwrap();
    std::fs::write(system.join("fsck.exfat"), "bin").unwrap();
    let stage = d.path().join("stage");
    let script = stage_repair(&d.path().join("card"), &stage).unwrap();
    assert_eq!(script, stage.join("repair.sh"));
    assert!(script.is_file());
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(stage.join("fsck.exfat"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o111, 0o111, "the staged checker cannot run");
}

#[test]
fn a_cpu_cap_holds_the_clock_down_and_none_lets_it_run_to_its_top() {
    let d = sysfs("255", "87");
    let policy = d.path().join("devices/system/cpu/cpufreq/policy0");
    fs::create_dir_all(&policy).unwrap();
    fs::write(policy.join("cpuinfo_max_freq"), "1512000\n").unwrap();
    fs::write(policy.join("scaling_max_freq"), "1512000\n").unwrap();
    let mut p = platform(&d);
    let cap = |p: &mut DevicePlatform, khz| {
        p.set_cpu_cap(khz);
        fs::read_to_string(policy.join("scaling_max_freq")).unwrap()
    };
    assert_eq!(cap(&mut p, Some(720_000)), "720000");
    assert_eq!(
        cap(&mut p, Some(9_000_000)),
        "1512000",
        "a cap past the top"
    );
    assert_eq!(cap(&mut p, None), "1512000");
}

#[test]
fn a_cap_between_two_clocks_takes_the_higher() {
    let rk3566 = "408000 600000 816000 1104000 1416000 1608000 1800000 \n";
    assert_eq!(cartridge_power::clock_at_least(rk3566, 720_000), Some(816_000));
    assert_eq!(cartridge_power::clock_at_least(rk3566, 816_000), Some(816_000));
}

#[test]
fn a_cap_above_every_clock_takes_the_top_and_none_without_a_table() {
    assert_eq!(
        cartridge_power::clock_at_least("480000 720000", 2_000_000),
        Some(720_000)
    );
    assert_eq!(cartridge_power::clock_at_least("", 720_000), None);
}

fn cluster(root: &std::path::Path, n: usize, cpus: &str, top: &str) -> std::path::PathBuf {
    let policy = root.join(format!("devices/system/cpu/cpufreq/policy{n}"));
    fs::create_dir_all(&policy).unwrap();
    fs::write(policy.join("related_cpus"), format!("{cpus}\n")).unwrap();
    fs::write(policy.join("cpuinfo_max_freq"), format!("{top}\n")).unwrap();
    fs::write(policy.join("scaling_max_freq"), format!("{top}\n")).unwrap();
    policy
}

#[test]
fn the_fastest_cluster_is_the_one_with_the_highest_top_clock() {
    let d = tempfile::tempdir().unwrap();
    cluster(d.path(), 0, "0 1 2 3", "2016000");
    cluster(d.path(), 4, "4 5 6 7", "2208000");
    assert_eq!(cartridge_power::fastest_cpus(d.path()), Some(vec![4, 5, 6, 7]));
}

#[test]
fn one_cluster_or_alike_ones_name_no_fastest() {
    let d = tempfile::tempdir().unwrap();
    cluster(d.path(), 0, "0 1 2 3", "1512000");
    assert_eq!(cartridge_power::fastest_cpus(d.path()), None);
    assert_eq!(cartridge_power::fastest_cpus(&d.path().join("none")), None);
}

#[test]
fn a_cpu_cap_holds_every_cluster_down() {
    let d = sysfs("255", "87");
    let little = cluster(d.path(), 0, "0 1 2 3", "2016000");
    let big = cluster(d.path(), 4, "4 5 6 7", "2208000");
    let mut p = platform(&d);
    p.set_cpu_cap(Some(1_200_000));
    assert_eq!(fs::read_to_string(little.join("scaling_max_freq")).unwrap(), "1200000");
    assert_eq!(fs::read_to_string(big.join("scaling_max_freq")).unwrap(), "1200000");
    p.set_cpu_cap(None);
    assert_eq!(fs::read_to_string(big.join("scaling_max_freq")).unwrap(), "2208000");
}

#[test]
fn the_gkds_backlight_steps_evenly_from_the_least_that_looks_dimmer() {
    use cartridge_power::BacklightCurve;
    let gkd = BacklightCurve::for_target(Some("gkd350hultra"));
    assert_eq!(gkd, BacklightCurve::GKD);
    assert_eq!(gkd.value(0, 255), 36);
    assert_eq!(gkd.value(20, 255), 255);
    let steps: Vec<u32> = (0..=20).map(|s| gkd.value(s, 255)).collect();
    let gaps: Vec<u32> = steps.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.iter().all(|g| (10..=12).contains(g)), "{gaps:?}");
    assert_eq!(BacklightCurve::for_target(Some("rg35xxsp")), BacklightCurve::SQUARED);
}

#[test]
fn the_gkds_jack_is_read_off_its_detect_pin() {
    let out = " gpio-130 (                    |avrman-hp-con       ) out lo \n gpio-134 (                    |avrman-hp-det       ) in  lo IRQ \n";
    let plugged = " gpio-130 (                    |avrman-hp-con       ) out hi \n gpio-134 (                    |avrman-hp-det       ) in  hi IRQ \n";
    assert!(!cartridge_power::headphones_in(out));
    assert!(cartridge_power::headphones_in(plugged));
}
