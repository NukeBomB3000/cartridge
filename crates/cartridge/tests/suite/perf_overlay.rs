use cartridge::perf_overlay::{cpu_mhz, parse_cpu_line, PerfMeter};

#[test]
fn proc_stat_gives_the_cpus_time_and_the_part_idle() {
    assert_eq!(
        parse_cpu_line("cpu  100 5 50 800 20 3 2 0 0 0"),
        Some((980, 820))
    );
    assert_eq!(parse_cpu_line("cpu0 1 2 3 4 5"), None, "a single CPU's line");
    assert_eq!(parse_cpu_line("intr 1 2 3"), None);
}

#[test]
fn the_fastest_cpu_is_the_clock_shown() {
    let d = tempfile::tempdir().unwrap();
    for (cpu, khz) in [("cpu0", "1008000"), ("cpu4", "2016000")] {
        let f = d.path().join(cpu).join("cpufreq");
        std::fs::create_dir_all(&f).unwrap();
        std::fs::write(f.join("scaling_cur_freq"), format!("{khz}\n")).unwrap();
    }
    std::fs::create_dir_all(d.path().join("cpufreq")).unwrap();
    assert_eq!(cpu_mhz(d.path()), Some(2016));
}

#[test]
fn the_frames_are_counted_over_each_half_second() {
    let mut m = PerfMeter::default();
    assert!(m.tick(1_000, 0, true, Some("NORMAL")), "the first lines");
    assert!(!m.tick(1_200, 12, true, Some("NORMAL")), "read again too soon");
    m.tick(1_500, 30, true, Some("NORMAL"));
    let lines = &m.lines().0;
    assert_eq!(lines[0], "60.0 FPS");
    assert!(lines[1].starts_with("CPU"));
    assert_eq!(lines.last().map(String::as_str), Some("PERF NORMAL"));
    m.tick(2_000, 30, false, None);
    assert_eq!(m.lines().0[0], "0.0 FPS UI");
    assert_eq!(m.lines().0.len(), 2, "no mode outside a game");
}
