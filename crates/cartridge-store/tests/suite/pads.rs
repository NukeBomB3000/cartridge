use cartridge_store::pads::{key_of, read, stamp, write, PadLayout, PadPlayer, PadSetting};

const MAC: &str = "E4:17:D8:72:80:7E";

#[test]
fn a_pad_nobody_set_is_automatic_and_read_the_nintendo_way() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(read(d.path(), MAC), PadSetting::default());
    assert_eq!(PadSetting::default().player, PadPlayer::Auto);
    assert_eq!(PadSetting::default().layout, PadLayout::Nintendo);
}

#[test]
fn what_is_set_for_a_pad_is_there_the_next_time_it_connects_under_whatever_case() {
    let d = tempfile::tempdir().unwrap();
    let set = PadSetting {
        player: PadPlayer::Two,
        layout: PadLayout::Xbox,
    };
    write(d.path(), MAC, set).unwrap();
    assert_eq!(read(d.path(), MAC), set);
    assert_eq!(read(d.path(), &MAC.to_lowercase()), set);
    assert_eq!(key_of(MAC), "e4:17:d8:72:80:7e");
    assert!(stamp(d.path()).is_some());
}

#[test]
fn pads_are_kept_apart_and_one_set_back_to_the_defaults_leaves_no_line() {
    let d = tempfile::tempdir().unwrap();
    let one = PadSetting {
        player: PadPlayer::One,
        layout: PadLayout::Nintendo,
    };
    write(d.path(), MAC, one).unwrap();
    write(
        d.path(),
        "AA:BB:CC:DD:EE:FF",
        PadSetting {
            player: PadPlayer::Auto,
            layout: PadLayout::Xbox,
        },
    )
    .unwrap();
    assert_eq!(read(d.path(), MAC), one);
    assert_eq!(read(d.path(), "aa:bb:cc:dd:ee:ff").layout, PadLayout::Xbox);
    write(d.path(), MAC, PadSetting::default()).unwrap();
    let text = std::fs::read_to_string(d.path().join("Config/pads.ini")).unwrap();
    assert!(!text.contains("e4:17"), "{text}");
    assert!(text.contains("aa:bb"), "{text}");
}

#[test]
fn a_line_that_is_not_understood_falls_back_to_the_defaults_part_by_part() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    std::fs::write(
        d.path().join("Config/pads.ini"),
        "e4:17:d8:72:80:7e = 2,sega\naa:bb:cc:dd:ee:ff = banana\n",
    )
    .unwrap();
    assert_eq!(
        read(d.path(), MAC),
        PadSetting {
            player: PadPlayer::Two,
            layout: PadLayout::Nintendo
        }
    );
    assert_eq!(read(d.path(), "aa:bb:cc:dd:ee:ff"), PadSetting::default());
}

#[test]
fn the_player_and_the_layout_step_round() {
    assert_eq!(PadPlayer::Auto.step(true), PadPlayer::One);
    assert_eq!(PadPlayer::Two.step(true), PadPlayer::Auto);
    assert_eq!(PadPlayer::Auto.step(false), PadPlayer::Two);
    assert_eq!(PadLayout::Nintendo.toggled(), PadLayout::Xbox);
    assert_eq!(PadLayout::Xbox.toggled(), PadLayout::Nintendo);
}
