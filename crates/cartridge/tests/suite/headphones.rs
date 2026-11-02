use crate::common;

use std::sync::atomic::Ordering;

use cartridge_input::Action;
use cartridge_store::read_app_state;
use cartridge_ui::GaugeIcon;
use common::{app_playing_with_jack, tmp_root_with_carts};

#[test]
fn speaker_and_headphones_keep_their_own_volume() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let (mut a, jack) = app_playing_with_jack(d.path(), "Emerald");
    let speaker = a.volume();

    jack.store(true, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    assert_eq!(
        a.hud_icon(),
        GaugeIcon::Headphones,
        "plugging in did not show headphones"
    );
    for _ in 0..3 {
        a.apply(Action::VolumeDown);
    }
    let headphones = a.volume();
    assert!(
        headphones < speaker,
        "the buttons did not move the headphone level"
    );

    jack.store(false, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    assert_eq!(
        a.volume(),
        speaker,
        "the speaker came back at the headphone level"
    );
    assert_eq!(a.hud_icon(), GaugeIcon::Volume);

    jack.store(true, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    assert_eq!(
        a.volume(),
        headphones,
        "the headphone level was not remembered"
    );

    let saved = read_app_state(d.path());
    assert_eq!((saved.volume, saved.volume_hp), (speaker, headphones));
}

#[test]
fn muting_the_headphones_leaves_the_speaker_alone() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let (mut a, jack) = app_playing_with_jack(d.path(), "Emerald");
    let speaker = a.volume();

    jack.store(true, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    a.apply(Action::MuteToggle);
    assert_eq!(a.output_volume(), 0);
    assert_eq!(a.hud_icon(), GaugeIcon::Muted);

    jack.store(false, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    assert_eq!(a.output_volume(), speaker, "the speaker came back muted");

    jack.store(true, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    assert_eq!(
        a.output_volume(),
        0,
        "the headphones forgot they were muted"
    );

    let saved = read_app_state(d.path());
    assert_eq!((saved.muted, saved.muted_hp), (false, true));
}

#[test]
fn what_is_plugged_in_or_paired_has_a_level_of_its_own_apart_from_both() {
    use cartridge::app::route_is_external;
    let d = tmp_root_with_carts(&["Emerald"]);
    let (mut a, jack) = app_playing_with_jack(d.path(), "Emerald");
    let speaker = a.volume();
    // the jack's level is moved first, so that the three are all different
    jack.store(true, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    a.apply(Action::VolumeDown);
    let jack_level = a.volume();
    jack.store(false, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);

    // the sound goes to a USB card: its own level, 70 until it is moved, and the icon of
    // headphones
    a.set_external(true);
    assert_eq!(a.hud_icon(), GaugeIcon::Headphones);
    let external = a.volume();
    assert_eq!(external, 70);
    for _ in 0..4 {
        a.apply(Action::VolumeUp);
    }
    let louder = a.volume();
    assert!(
        louder > external,
        "the buttons did not move the external level"
    );
    a.apply(Action::VolumeDown);
    a.apply(Action::VolumeDown);
    assert!(a.volume() < louder);

    // and back to the speaker: its level is where it was left
    a.set_external(false);
    assert_eq!(
        a.volume(),
        speaker,
        "the speaker came back at the external level"
    );
    jack.store(true, Ordering::Relaxed);
    let at = a.now() + 1_000;
    a.tick_ms(at);
    assert_eq!(
        a.volume(),
        jack_level,
        "the jack came back at the external level"
    );

    // all three are kept on the card
    let saved = read_app_state(d.path());
    assert_eq!(saved.volume, speaker);
    assert_eq!(saved.volume_hp, jack_level);
    assert_ne!(saved.volume_ext, 70);

    assert!(!route_is_external(""));
    assert!(!route_is_external("speaker\n"));
    for route in ["usb:KA11", "hdmi", "bluetooth:AA:BB:CC:DD:EE:FF"] {
        assert!(route_is_external(route), "{route}");
    }
}

#[test]
fn a_mute_is_kept_for_each_output_apart_too() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let (mut a, _jack) = app_playing_with_jack(d.path(), "Emerald");
    a.set_external(true);
    a.apply(Action::VolumeDown);
    assert!(a.volume() < 70);
    a.set_external(false);
    assert!(!a.muted());
    assert_eq!(a.output_volume(), a.volume());
}

#[test]
fn what_is_plugged_in_plays_at_the_volumes_root_not_its_square_and_the_gauge_keeps_the_level() {
    use cartridge::audio::volume::gain;
    let d = tmp_root_with_carts(&["Emerald"]);
    let (mut a, _jack) = app_playing_with_jack(d.path(), "Emerald");
    // the speaker's: the level itself, played as its square
    let level = a.volume();
    assert_eq!(a.playback_volume(), level);
    a.set_external(true);
    for want in [10u8, 25, 40, 70, 100] {
        while a.volume() > want {
            a.apply(Action::VolumeDown);
        }
        while a.volume() < want {
            a.apply(Action::VolumeUp);
        }
        let level = a.volume();
        let played = gain(a.playback_volume());
        let root = (f32::from(level) / 100.0).sqrt();
        assert!(
            (played - root).abs() < 0.03,
            "{level}% plays at {played}, not near {root}"
        );
        assert!(
            played >= gain(level) - f32::EPSILON,
            "{level}% is quieter than the speaker's curve"
        );
        // the gauge shows the level the buttons made, not the one the sound is played at
        assert_eq!(a.output_volume(), level);
    }
    assert_eq!(a.playback_volume(), 100, "full is full");
    // mute is mute
    while a.volume() > 0 {
        a.apply(Action::VolumeDown);
    }
    assert_eq!(a.playback_volume(), 0);
}
