use cartridge_store::{move_config, read_app_state};

const FILES: [&str; 5] = [
    "cartridge.state",
    "selected_core.ini",
    "video_mode.ini",
    "cart_shell.ini",
    "theme.txt",
];

#[test]
fn the_players_files_move_from_system_to_config() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("System")).unwrap();
    for f in FILES {
        std::fs::write(d.path().join("System").join(f), f).unwrap();
    }
    std::fs::write(d.path().join("System/cartridge"), "binary").unwrap();

    move_config(d.path()).unwrap();

    for f in FILES {
        assert_eq!(
            std::fs::read_to_string(d.path().join("Config").join(f)).unwrap(),
            f
        );
        assert!(
            !d.path().join("System").join(f).exists(),
            "{f} was left behind"
        );
    }
    assert!(
        d.path().join("System/cartridge").exists(),
        "a shipped file moved"
    );
}

#[test]
fn a_file_already_in_config_is_not_overwritten() {
    let d = tempfile::tempdir().unwrap();
    for dir in ["System", "Config"] {
        std::fs::create_dir_all(d.path().join(dir)).unwrap();
    }
    std::fs::write(d.path().join("System/selected_core.ini"), "old").unwrap();
    std::fs::write(d.path().join("Config/selected_core.ini"), "new").unwrap();

    move_config(d.path()).unwrap();

    assert_eq!(
        std::fs::read_to_string(d.path().join("Config/selected_core.ini")).unwrap(),
        "new"
    );
}

#[test]
fn settings_written_before_the_move_are_still_read_after_it() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("System")).unwrap();
    std::fs::write(
        d.path().join("System/omega-zero.state"),
        "cart=Emerald\nbacklight=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=-240\n",
    )
    .unwrap();

    move_config(d.path()).unwrap();

    let s = read_app_state(d.path());
    assert_eq!(
        (s.cart.as_deref(), s.volume, s.utc_offset_min),
        (Some("Emerald"), 40, -240)
    );
}

#[test]
fn settings_from_before_the_rename_carry_over() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    std::fs::write(d.path().join("Config/omega-zero.state"), "cart=Emerald\nbacklight=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=-240\n").unwrap();

    move_config(d.path()).unwrap();

    assert_eq!(read_app_state(d.path()).volume, 40);
    assert!(!d.path().join("Config/omega-zero.state").exists());
}

#[test]
fn a_gkd_card_without_a_state_starts_quieter_and_one_with_keeps_its_own() {
    let d = tempfile::tempdir().unwrap();
    let fresh = cartridge_store::read_app_state_for(d.path(), Some("gkd350hultra"));
    assert_eq!((fresh.volume, fresh.volume_hp), (35, 30));
    let h700 = cartridge_store::read_app_state_for(d.path(), Some("rg35xxsp"));
    assert_eq!((h700.volume, h700.volume_hp), (60, 60));
    let mut kept = fresh.clone();
    kept.volume = 80;
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    cartridge_store::write_app_state(d.path(), &kept).unwrap();
    assert_eq!(cartridge_store::read_app_state_for(d.path(), Some("gkd350hultra")).volume, 80);
}
