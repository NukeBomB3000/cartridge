use cartridge_store::{read_app_state, write_app_state, AppState};

#[test]
fn the_headphone_level_round_trips_apart_from_the_speaker_level() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    let s = AppState {
        volume: 70,
        volume_hp: 20,
        ..Default::default()
    };
    write_app_state(d.path(), &s).unwrap();
    let back = read_app_state(d.path());
    assert_eq!((back.volume, back.volume_hp), (70, 20));
}

#[test]
fn a_state_from_before_headphones_uses_the_speaker_level_for_both() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    std::fs::write(
        d.path().join("Config/cartridge.state"),
        "cart=\ncart_platform=\nbacklight=5\nblue_light=0\nvolume=35\nmuted=0\nclock_set=1\nutc_offset_min=0\n",
    )
    .unwrap();
    let s = read_app_state(d.path());
    assert_eq!((s.volume, s.volume_hp), (35, 35));
}

#[test]
fn the_headphones_mute_round_trips_and_falls_back_to_the_speakers() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    let s = AppState {
        muted: false,
        muted_hp: true,
        ..Default::default()
    };
    write_app_state(d.path(), &s).unwrap();
    let back = read_app_state(d.path());
    assert_eq!((back.muted, back.muted_hp), (false, true));

    std::fs::write(
        d.path().join("Config/cartridge.state"),
        "cart=\ncart_platform=\nbacklight=5\nblue_light=0\nvolume=35\nmuted=1\nclock_set=1\nutc_offset_min=0\n",
    )
    .unwrap();
    let old = read_app_state(d.path());
    assert_eq!((old.muted, old.muted_hp), (true, true));
}

#[test]
fn the_level_of_what_is_plugged_in_is_kept_apart_and_a_file_without_it_gets_the_default() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    let s = AppState {
        volume: 15,
        volume_ext: 85,
        muted_ext: true,
        ..Default::default()
    };
    write_app_state(d.path(), &s).unwrap();
    let back = read_app_state(d.path());
    assert_eq!(
        (back.volume, back.volume_ext, back.muted_ext),
        (15, 85, true)
    );
    // a file from before it has the default
    let text = std::fs::read_to_string(d.path().join("Config/cartridge.state")).unwrap();
    let old: String = text
        .lines()
        .filter(|l| !l.starts_with("volume_ext") && !l.starts_with("muted_ext"))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(d.path().join("Config/cartridge.state"), old).unwrap();
    let back = read_app_state(d.path());
    assert_eq!(
        (back.volume, back.volume_ext, back.muted_ext),
        (15, 70, false)
    );
}
