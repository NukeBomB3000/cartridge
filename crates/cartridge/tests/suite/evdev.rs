use std::fs;
use std::path::Path;

use cartridge::input::evdev::{decode, has_bit, pick_devices, to_raw, EVENT_BYTES};
use cartridge_input::{Btn, RawEvent};

fn packet(kind: u16, code: u16, value: i32) -> [u8; EVENT_BYTES] {
    let mut b = [0x11u8; EVENT_BYTES];
    b[16] = kind as u8;
    b[17] = (kind >> 8) as u8;
    b[18] = code as u8;
    b[19] = (code >> 8) as u8;
    b[20..24].copy_from_slice(&value.to_le_bytes());
    b
}

const EV_KEY: u16 = 0x01;
const EV_SW: u16 = 0x05;
const EV_SYN: u16 = 0x00;
const CODE_R1: u16 = 0x135;
const KEY_VOLUMEUP: u16 = 115;
const SW_LID: u16 = 0x00;

#[test]
fn a_key_press_decodes_from_the_evdev_byte_layout() {
    let down = decode(&packet(EV_KEY, CODE_R1, 1)).and_then(to_raw);
    assert_eq!(down, Some(RawEvent::Down(Btn::R1)));
    let up = decode(&packet(EV_KEY, CODE_R1, 0)).and_then(to_raw);
    assert_eq!(up, Some(RawEvent::Up(Btn::R1)));
    let vol = decode(&packet(EV_KEY, KEY_VOLUMEUP, 1)).and_then(to_raw);
    assert_eq!(vol, Some(RawEvent::Down(Btn::VolUp)));
}

#[test]
fn autorepeat_is_not_a_press() {
    assert_eq!(decode(&packet(EV_KEY, CODE_R1, 2)).and_then(to_raw), None);
}

#[test]
fn the_lid_arrives_as_a_switch_rather_than_a_key() {
    let shut = decode(&packet(EV_SW, SW_LID, 1)).and_then(to_raw);
    assert_eq!(shut, Some(RawEvent::Down(Btn::Lid)));
    let open = decode(&packet(EV_SW, SW_LID, 0)).and_then(to_raw);
    assert_eq!(open, Some(RawEvent::Up(Btn::Lid)));
    assert_ne!(
        decode(&packet(EV_KEY, SW_LID, 1)).and_then(to_raw),
        Some(RawEvent::Down(Btn::Lid))
    );
}

#[test]
fn frame_markers_and_unmapped_codes_are_dropped() {
    assert_eq!(decode(&packet(EV_SYN, 0, 0)).and_then(to_raw), None);
    assert_eq!(decode(&packet(EV_KEY, 0x2ff, 1)).and_then(to_raw), None);
}

#[test]
fn a_short_read_decodes_to_nothing_rather_than_panicking() {
    assert!(decode(&[0u8; EVENT_BYTES - 1]).is_none());
    assert!(decode(&[]).is_none());
}

#[test]
fn a_capability_bitmask_is_indexed_from_the_last_word() {
    assert!(has_bit("10 0", 68));
    assert!(!has_bit("10 0", 4));
    assert!(has_bit("8", 3));
    assert!(!has_bit("", 0));
    assert!(!has_bit("0 0 0", 300));
}

fn write(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn input_tree() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let (dev, sys) = (d.path().join("dev/input"), d.path().join("sys/class/input"));
    for node in ["event0", "event1", "event2", "mice"] {
        write(&dev.join(node), "");
    }
    write(&sys.join("event0/device/name"), "axp2202-pek\n");
    write(&sys.join("event0/device/capabilities/key"), "0\n");
    write(&sys.join("event1/device/name"), "gpio-keys\n");
    write(
        &sys.join("event1/device/capabilities/key"),
        "1000000000000 0 0 0 0\n",
    );
    write(&sys.join("event2/device/name"), "gpio-keys-lid\n");
    write(&sys.join("event2/device/capabilities/key"), "0\n");
    write(&sys.join("event2/device/capabilities/sw"), "1\n");
    d
}

#[test]
fn devices_are_picked_by_capability_and_never_by_position() {
    let d = input_tree();
    let picked = pick_devices(
        &d.path().join("dev/input"),
        &d.path().join("sys/class/input"),
    );
    let names: Vec<_> = picked
        .iter()
        .filter_map(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["event1", "event2"]);
}

#[test]
fn an_input_node_with_no_sysfs_entry_is_skipped_rather_than_opened() {
    let d = tempfile::tempdir().unwrap();
    write(&d.path().join("dev/input/event0"), "");
    let picked = pick_devices(
        &d.path().join("dev/input"),
        &d.path().join("sys/class/input"),
    );
    assert!(picked.is_empty(), "{picked:?}");
}

#[test]
fn the_survey_reports_the_nodes_that_were_not_opened_too() {
    let d = input_tree();
    let lines = cartridge::input::trace::survey(
        &d.path().join("dev/input"),
        &d.path().join("sys/class/input"),
    );
    let line = |node: &str| {
        lines
            .iter()
            .find(|l| l.contains(node))
            .unwrap_or_else(|| panic!("{node} was left out of the survey: {lines:?}"))
            .clone()
    };
    assert!(line("event0").contains("skipped"), "{}", line("event0"));
    assert!(
        line("event0").contains("axp2202-pek"),
        "the survey did not name the node: {}",
        line("event0")
    );
    assert!(line("event1").contains("opened"), "{}", line("event1"));
    assert!(line("event2").contains("opened"), "{}", line("event2"));
}

#[test]
fn an_unmapped_code_is_traced_by_number_rather_than_dropped() {
    let ev = |code| cartridge::input::evdev::Ev {
        kind: EV_KEY,
        code,
        value: 1,
    };
    let mapped = cartridge::input::trace::event_line("event1", 12, ev(CODE_R1));
    assert!(mapped.contains("R1"), "{mapped}");
    let unmapped = cartridge::input::trace::event_line("event1", 13, ev(0x2ff));
    assert!(unmapped.contains("0x2ff"), "{unmapped}");
    assert!(
        unmapped.contains("unmapped"),
        "an unknown code has to say so, or it looks like nothing arrived: {unmapped}"
    );
}

#[test]
fn a_trace_writes_the_survey_to_the_card() {
    let d = input_tree();
    let card = tempfile::tempdir().unwrap();
    let input = cartridge::input::DeviceInput::open_in(
        &d.path().join("dev/input"),
        &d.path().join("sys/class/input"),
        card.path(),
        true,
    );
    drop(input);
    let log = std::fs::read_to_string(card.path().join("input-trace.log"))
        .expect("no trace file reached the card");
    assert!(log.contains("event0 skipped"), "{log}");
    assert!(log.contains("event1 opened"), "{log}");
    assert!(log.contains("gpio-keys-lid"), "{log}");
}

#[test]
fn no_trace_file_is_written_unless_one_was_asked_for() {
    let d = input_tree();
    let card = tempfile::tempdir().unwrap();
    let input = cartridge::input::DeviceInput::open_in(
        &d.path().join("dev/input"),
        &d.path().join("sys/class/input"),
        card.path(),
        false,
    );
    drop(input);
    assert!(!card.path().join("input-trace.log").exists());
}

#[test]
fn the_pad_is_polled_as_fast_as_the_kernel_tick_allows() {
    let d = input_tree();
    let sys = d.path().join("sys/class/input");
    write(&sys.join("event1/device/poll"), "20\n");
    write(&sys.join("event0/device/poll"), "20\n");
    let card = tempfile::tempdir().unwrap();
    let input = cartridge::input::DeviceInput::open_in(
        &d.path().join("dev/input"),
        &sys,
        card.path(),
        false,
    );
    drop(input);
    let poll = |node: &str| std::fs::read_to_string(sys.join(node).join("device/poll")).unwrap();
    assert_eq!(
        poll("event1").trim(),
        "10",
        "the pad is still polled at 20 ms"
    );
    assert_eq!(
        poll("event0").trim(),
        "20",
        "a node cartridge does not read was changed"
    );
}

#[test]
fn a_pad_already_polled_faster_is_left_alone() {
    let d = input_tree();
    let sys = d.path().join("sys/class/input");
    write(&sys.join("event1/device/poll"), "5\n");
    let card = tempfile::tempdir().unwrap();
    drop(cartridge::input::DeviceInput::open_in(
        &d.path().join("dev/input"),
        &sys,
        card.path(),
        false,
    ));
    let poll = std::fs::read_to_string(sys.join("event1/device/poll")).unwrap();
    assert_eq!(poll.trim(), "5");
}

#[test]
fn the_pad_maps_by_the_codes_the_device_sends() {
    let expected = [
        (0x130, Btn::A),
        (0x131, Btn::B),
        (0x132, Btn::Y),
        (0x133, Btn::X),
        (0x134, Btn::L1),
        (0x135, Btn::R1),
        (0x136, Btn::Select),
        (0x137, Btn::Start),
        (0x138, Btn::Menu),
        (0x13a, Btn::L2),
        (0x13b, Btn::R2),
        (0x139, Btn::L3),
        (0x13c, Btn::R3),
        (115, Btn::VolUp),
        (114, Btn::VolDown),
        (116, Btn::Power),
    ];
    for (code, want) in expected {
        assert_eq!(
            cartridge::input::evdev::code_to_btn(code),
            Some(want),
            "code {code:#x}"
        );
    }
}

#[test]
fn the_menu_buttons_second_code_is_swallowed() {
    assert_eq!(cartridge::input::evdev::code_to_btn(0x162), None);
}

#[test]
fn the_d_pad_arrives_as_a_hat_rather_than_as_keys() {
    let mut hat = cartridge::input::evdev::Hat::default();
    let ev = |code, value| cartridge::input::evdev::Ev {
        kind: cartridge::input::evdev::EV_ABS,
        code,
        value,
    };
    assert_eq!(hat.feed(ev(0x11, -1)), vec![RawEvent::Down(Btn::Up)]);
    assert_eq!(hat.feed(ev(0x11, 0)), vec![RawEvent::Up(Btn::Up)]);
    assert_eq!(hat.feed(ev(0x11, 1)), vec![RawEvent::Down(Btn::Down)]);
    assert_eq!(hat.feed(ev(0x11, 0)), vec![RawEvent::Up(Btn::Down)]);
    assert_eq!(hat.feed(ev(0x10, -1)), vec![RawEvent::Down(Btn::Left)]);
    assert_eq!(hat.feed(ev(0x10, 0)), vec![RawEvent::Up(Btn::Left)]);
    assert_eq!(hat.feed(ev(0x10, 1)), vec![RawEvent::Down(Btn::Right)]);
    assert_eq!(hat.feed(ev(0x10, 0)), vec![RawEvent::Up(Btn::Right)]);
}

#[test]
fn a_hat_swung_end_to_end_releases_before_it_presses() {
    let mut hat = cartridge::input::evdev::Hat::default();
    let ev = |code, value| cartridge::input::evdev::Ev {
        kind: cartridge::input::evdev::EV_ABS,
        code,
        value,
    };
    assert_eq!(hat.feed(ev(0x10, -1)), vec![RawEvent::Down(Btn::Left)]);
    assert_eq!(
        hat.feed(ev(0x10, 1)),
        vec![RawEvent::Up(Btn::Left), RawEvent::Down(Btn::Right)]
    );
    assert!(hat.feed(ev(0x10, 1)).is_empty());
}

#[test]
fn a_stick_pushed_far_enough_presses_the_d_pad_and_lets_go_further_back() {
    let mut hat = cartridge::input::evdev::Hat::default();
    let ev = |code, value| cartridge::input::evdev::Ev {
        kind: cartridge::input::evdev::EV_ABS,
        code,
        value,
    };
    assert!(
        hat.feed(ev(0x02, 1500)).is_empty(),
        "a nudge is not a press"
    );
    assert_eq!(hat.feed(ev(0x02, 3000)), vec![RawEvent::Down(Btn::Right)]);
    assert!(
        hat.feed(ev(0x02, 1500)).is_empty(),
        "held near the edge it stays pressed"
    );
    assert_eq!(hat.feed(ev(0x02, 500)), vec![RawEvent::Up(Btn::Right)]);
    assert_eq!(hat.feed(ev(0x03, -4096)), vec![RawEvent::Down(Btn::Up)]);
    assert_eq!(hat.feed(ev(0x03, 0)), vec![RawEvent::Up(Btn::Up)]);
    assert_eq!(hat.feed(ev(0x05, 4096)), vec![RawEvent::Down(Btn::Down)]);
    assert_eq!(hat.feed(ev(0x04, -4096)), vec![RawEvent::Down(Btn::Left)]);
    assert_eq!(hat.feed(ev(0x04, 0)), vec![RawEvent::Up(Btn::Left)]);

    // a game that reads the sticks has them to itself: the d-pad is not pressed as well, but
    // the cores are given the axis as it is
    cartridge_retro::analog::set_game_owns_sticks(true);
    assert!(hat.feed(ev(0x02, 4096)).is_empty());
    assert_eq!(cartridge_retro::analog::axis(0), i16::MAX);
    assert!(hat.feed(ev(0x02, 0)).is_empty());
    cartridge_retro::analog::set_game_owns_sticks(false);
    assert_eq!(cartridge_retro::analog::axis(0), 0);
}

#[test]
fn the_node_carrying_only_the_power_key_is_opened() {
    let d = tempfile::tempdir().unwrap();
    let (dev, sys) = (d.path().join("dev/input"), d.path().join("sys/class/input"));
    write(&dev.join("event0"), "");
    write(&sys.join("event0/device/name"), "axp2202-pek\n");
    write(
        &sys.join("event0/device/capabilities/key"),
        "10000000000000 0\n",
    );
    assert_eq!(
        pick_devices(&dev, &sys).len(),
        1,
        "the power node was skipped"
    );
}

#[test]
fn a_hat_axis_is_traced_as_the_axis_it_is() {
    let line = cartridge::input::trace::event_line(
        "event1",
        9,
        cartridge::input::evdev::Ev {
            kind: cartridge::input::evdev::EV_ABS,
            code: 0x11,
            value: -1,
        },
    );
    assert!(line.contains("hat0y"), "{line}");
    assert!(!line.contains("ignored"), "{line}");
}

mod pads {
    use cartridge::input::evdev::{
        layout_of, to_raw_for, Ev, Hat, Layout, PadAxes, Range, ABS_RX, ABS_RZ, ABS_X, ABS_Y,
        ABS_Z, EV_ABS, EV_KEY,
    };
    use cartridge_input::{Btn, RawEvent};

    fn key(code: u16, value: i32) -> Ev {
        Ev {
            kind: EV_KEY,
            code,
            value,
        }
    }

    fn axis(code: u16, value: i32) -> Ev {
        Ev {
            kind: EV_ABS,
            code,
            value,
        }
    }

    fn axes() -> PadAxes {
        PadAxes::new([Range::STICK; 4], [Range::TRIGGER; 2])
    }

    #[test]
    fn a_pad_has_its_east_button_as_a_and_its_south_one_as_b() {
        let east = to_raw_for(Layout::Pad, key(0x131, 1));
        assert_eq!(east, Some(RawEvent::Down(Btn::A)));
        let south = to_raw_for(Layout::Pad, key(0x130, 0));
        assert_eq!(south, Some(RawEvent::Up(Btn::B)));
        // the handheld's own code 0x130 is its A
        let own = to_raw_for(Layout::Handheld, key(0x130, 1));
        assert_eq!(own, Some(RawEvent::Down(Btn::A)));
    }

    #[test]
    fn a_pads_shoulders_select_start_and_mode_are_the_handhelds() {
        let codes = [
            (0x136, Btn::L1),
            (0x137, Btn::R1),
            (0x138, Btn::L2),
            (0x139, Btn::R2),
            (0x13a, Btn::Select),
            (0x13b, Btn::Start),
            (0x13c, Btn::Menu),
            (0x13d, Btn::L3),
            (0x13e, Btn::R3),
        ];
        for (code, btn) in codes {
            assert_eq!(
                to_raw_for(Layout::Pad, key(code, 1)),
                Some(RawEvent::Down(btn))
            );
        }
    }

    #[test]
    fn a_stick_is_scaled_to_the_handhelds_range_whatever_the_pads() {
        assert_eq!(Range::STICK.stick(0), 0);
        assert_eq!(Range::STICK.stick(32767), 4095);
        assert_eq!(Range::STICK.stick(-32768), -4096);
        // a pad whose sticks go 0 to 255 rests at the middle
        let byte = Range { min: 0, max: 255 };
        assert_eq!(byte.stick(127).abs() <= 32, true);
        assert!(byte.stick(255) >= 4064);
        assert!(byte.stick(0) <= -4064);
    }

    #[test]
    fn a_pushed_stick_presses_the_d_pad_and_lets_go() {
        let mut hat = Hat::default();
        let mut axes = axes();
        let right = axes.feed(&mut hat, axis(ABS_X, 30000));
        assert_eq!(right, vec![RawEvent::Down(Btn::Right)]);
        let back = axes.feed(&mut hat, axis(ABS_X, 0));
        assert_eq!(back, vec![RawEvent::Up(Btn::Right)]);
        let down = axes.feed(&mut hat, axis(ABS_Y, 30000));
        assert_eq!(down, vec![RawEvent::Down(Btn::Down)]);
    }

    #[test]
    fn a_trigger_presses_l2_past_half_its_way() {
        let mut hat = Hat::default();
        let mut axes = axes();
        assert!(axes.feed(&mut hat, axis(ABS_Z, 60)).is_empty());
        assert_eq!(
            axes.feed(&mut hat, axis(ABS_Z, 200)),
            vec![RawEvent::Down(Btn::L2)]
        );
        assert!(axes.feed(&mut hat, axis(ABS_Z, 220)).is_empty());
        assert_eq!(
            axes.feed(&mut hat, axis(ABS_Z, 10)),
            vec![RawEvent::Up(Btn::L2)]
        );
        assert_eq!(
            axes.feed(&mut hat, axis(ABS_RZ, 255)),
            vec![RawEvent::Down(Btn::R2)]
        );
    }

    #[test]
    fn the_right_stick_does_not_press_the_d_pad_as_a_trigger() {
        let mut hat = Hat::default();
        let mut axes = axes();
        let out = axes.feed(&mut hat, axis(ABS_RX, 30000));
        assert_eq!(out, vec![RawEvent::Down(Btn::Right)]);
    }

    #[test]
    fn a_node_on_the_bluetooth_bus_is_a_pad_and_a_builtin_one_is_not() {
        let d = tempfile::tempdir().unwrap();
        let sys = d.path();
        for (event, bus) in [("event3", "0005"), ("event1", "0019")] {
            let dir = sys.join(event).join("device/id");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("bustype"), format!("{bus}\n")).unwrap();
        }
        assert_eq!(layout_of(sys, &sys.join("event3")), Layout::Pad);
        assert_eq!(layout_of(sys, &sys.join("event1")), Layout::Handheld);
    }

    #[test]
    fn the_face_buttons_are_read_by_place_or_by_the_names_on_an_xbox_pad() {
        use cartridge::input::evdev::to_raw_laid;
        use cartridge_store::pads::PadLayout;
        let press = |layout, code| to_raw_laid(Layout::Pad, layout, key(code, 1));
        // south 0x130, east 0x131, west 0x134, north 0x133
        for (code, nintendo, xbox) in [
            (0x130, Btn::B, Btn::A),
            (0x131, Btn::A, Btn::B),
            (0x134, Btn::Y, Btn::X),
            (0x133, Btn::X, Btn::Y),
        ] {
            assert_eq!(
                press(PadLayout::Nintendo, code),
                Some(RawEvent::Down(nintendo))
            );
            assert_eq!(press(PadLayout::Xbox, code), Some(RawEvent::Down(xbox)));
        }
        // the shoulders, the middle buttons and the sticks' clicks are the same either way
        for code in [
            0x136, 0x137, 0x138, 0x139, 0x13a, 0x13b, 0x13c, 0x13d, 0x13e,
        ] {
            assert_eq!(
                press(PadLayout::Nintendo, code),
                press(PadLayout::Xbox, code),
                "{code:#x}"
            );
        }
        // and the handheld's own buttons are not turned by a pad's setting
        assert_eq!(
            to_raw_laid(Layout::Handheld, PadLayout::Xbox, key(0x130, 1)),
            to_raw_for(Layout::Handheld, key(0x130, 1))
        );
    }

    #[test]
    fn a_player_given_to_a_pad_wins_over_the_order_the_pads_came_in() {
        use cartridge::input::evdev::Ports;
        use cartridge_store::pads::PadPlayer;
        use std::path::Path;
        let ports = Ports::default();
        let (a, b) = (Path::new("/e3"), Path::new("/e4"));
        ports.add(a);
        // alone, automatic is the second player: given the first, it plays beside the handheld
        assert!(ports.second_as(a, PadPlayer::Auto));
        assert!(!ports.second_as(a, PadPlayer::One));
        ports.add(b);
        assert!(!ports.second_as(a, PadPlayer::Auto));
        assert!(ports.second_as(a, PadPlayer::Two));
        assert!(!ports.second_as(b, PadPlayer::One));
        // a pad nothing is known of is nobody's, whatever it is given
        assert!(!ports.second_as(Path::new("/x"), PadPlayer::Auto));
    }

    #[test]
    fn a_pad_is_known_by_the_address_it_connected_with() {
        use cartridge::input::evdev::address_of;
        let d = tempfile::tempdir().unwrap();
        let sys = d.path();
        std::fs::create_dir_all(sys.join("event3/device")).unwrap();
        std::fs::write(sys.join("event3/device/uniq"), "E4:17:D8:72:80:7E\n").unwrap();
        std::fs::create_dir_all(sys.join("event1/device")).unwrap();
        std::fs::write(sys.join("event1/device/uniq"), "\n").unwrap();
        assert_eq!(
            address_of(sys, &sys.join("event3")).as_deref(),
            Some("e4:17:d8:72:80:7e")
        );
        assert_eq!(address_of(sys, &sys.join("event1")), None);
        assert_eq!(address_of(sys, &sys.join("event9")), None);
    }

    #[test]
    fn a_pad_setting_changed_while_it_is_in_use_is_read_again() {
        use cartridge::input::PadConfig;
        use cartridge_store::pads::{write, PadLayout, PadPlayer, PadSetting};
        let d = tempfile::tempdir().unwrap();
        let mac = "e4:17:d8:72:80:7e";
        let mut config = PadConfig::new(d.path(), Some(mac.into()));
        assert_eq!(config.current(), PadSetting::default());
        let set = PadSetting {
            player: PadPlayer::Two,
            layout: PadLayout::Xbox,
        };
        write(d.path(), mac, set).unwrap();
        let mut seen = config.current();
        for _ in 0..40 {
            if seen == set {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            seen = config.current();
        }
        assert_eq!(seen, set);
        // a pad with no address has none to keep: it is read as the defaults
        let mut anon = PadConfig::new(d.path(), None);
        assert_eq!(anon.current(), PadSetting::default());
    }

    #[test]
    fn a_lone_pad_is_the_second_player_and_the_handheld_the_first() {
        use cartridge::input::evdev::Ports;
        use std::path::Path;
        let ports = Ports::default();
        let (a, b, c) = (Path::new("/e3"), Path::new("/e4"), Path::new("/e5"));
        ports.add(a);
        assert!(ports.second(a));
        // a second pad makes the first the first player, who plays as the handheld does
        ports.add(b);
        assert!(!ports.second(a));
        assert!(ports.second(b));
        ports.add(c);
        assert!(ports.second(c));
        // the first goes: the next in line is the lone one's second player again only when alone
        ports.remove(a);
        assert!(!ports.second(b));
        ports.remove(c);
        assert!(ports.second(b));
        assert!(!ports.second(Path::new("/headphones")));
    }

    #[test]
    fn the_second_players_game_buttons_are_a_port_of_their_own() {
        use cartridge::input::evdev::as_second;
        assert_eq!(
            as_second(RawEvent::Down(Btn::A)),
            RawEvent::SecondDown(Btn::A)
        );
        assert_eq!(
            as_second(RawEvent::Up(Btn::Start)),
            RawEvent::SecondUp(Btn::Start)
        );
        // the system's own buttons are anyone's
        assert_eq!(
            as_second(RawEvent::Down(Btn::Menu)),
            RawEvent::Down(Btn::Menu)
        );
        assert_eq!(
            as_second(RawEvent::Down(Btn::VolUp)),
            RawEvent::Down(Btn::VolUp)
        );
    }

    #[test]
    fn a_second_pads_stick_leaves_the_first_players_axes_alone() {
        let mut hat = Hat::default();
        hat.second = true;
        let mut axes = axes();
        // pushed right, it still presses the d-pad of its own
        let out = axes.feed(&mut hat, axis(ABS_X, 30000));
        assert_eq!(out, vec![RawEvent::Down(Btn::Right)]);
    }
}

mod labelled {
    use std::fs;
    use std::path::Path;

    use cartridge::input::evdev::{label_to_btn, labelled_keys};
    use cartridge_input::Btn;

    fn key(of_node: &Path, child: &str, label: &str, code: u32) {
        let dir = of_node.join(child);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("label"), format!("{label}\0")).unwrap();
        fs::write(dir.join("linux,code"), code.to_be_bytes()).unwrap();
    }

    #[test]
    fn the_rg_arc_joypad_reads_by_its_labels() {
        let sys = tempfile::tempdir().unwrap();
        let of_node = sys.path().join("event6/device/device/of_node");
        key(&of_node, "button-a", "A", 0x130);
        key(&of_node, "button-b", "B", 0x131);
        key(&of_node, "button-c", "C", 0x132);
        key(&of_node, "button-x", "X", 0x133);
        key(&of_node, "button-y", "Y", 0x134);
        key(&of_node, "button-up", "DPAD-UP", 0x220);
        fs::write(of_node.join("compatible"), "gpio-keys\0").unwrap();
        let keys = labelled_keys(sys.path(), &sys.path().join("event6"));
        assert_eq!(
            keys,
            vec![
                (0x130, Btn::A),
                (0x131, Btn::B),
                (0x133, Btn::X),
                (0x134, Btn::Y),
                (0x220, Btn::Up)
            ]
        );
    }

    #[test]
    fn the_lone_mode_key_is_the_menu_and_a_node_without_a_tree_has_no_labels() {
        assert_eq!(label_to_btn("MODE"), Some(Btn::Menu));
        assert_eq!(label_to_btn("TL2"), Some(Btn::L2));
        assert_eq!(label_to_btn("Z"), None);
        let sys = tempfile::tempdir().unwrap();
        assert!(labelled_keys(sys.path(), &sys.path().join("event3")).is_empty());
    }
}
