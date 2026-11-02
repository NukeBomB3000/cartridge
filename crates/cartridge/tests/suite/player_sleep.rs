use crate::common;

use std::sync::Arc;
use std::time::Duration;

use cartridge::app::{App, Phase};
use cartridge::audio::Ring;
use cartridge_input::{Action, Btn};
use cartridge_store::Platform;
use common::{app_playing_in, panel, tmp_root_with_carts};

/// A card with one folder of songs, and a file in each of the other media, and an app standing
/// on that folder's tape with the sound's ring given.
fn card() -> tempfile::TempDir {
    let d = tmp_root_with_carts(&["Emerald"]);
    let album = d.path().join("Music/Album");
    std::fs::create_dir_all(&album).unwrap();
    std::fs::write(album.join("1.wav"), silent_wav(600)).unwrap();
    d
}

/// A WAV of `secs` seconds of silence, 8 kHz, 8 bits, mono: long enough not to end in a test.
fn silent_wav(secs: u32) -> Vec<u8> {
    let data = 8_000 * secs;
    let mut w = Vec::new();
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&8_000u32.to_le_bytes());
    w.extend_from_slice(&8_000u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&8u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data.to_le_bytes());
    w.resize(w.len() + data as usize, 0x80);
    w
}

fn run(a: &mut App, frames: u32) {
    for _ in 0..frames {
        a.update(1.0 / 60.0);
    }
}

fn open_music(d: &std::path::Path) -> App {
    let mut a = common::boot(d);
    a.set_power(panel(d, Duration::from_secs(300)).0);
    a.set_audio_ring(Arc::new(Ring::new(48_000)));
    run(&mut a, 30);
    for _ in 0..32 {
        if a.selected_cart().map(|c| c.platform) == Some(Platform::Music) {
            break;
        }
        a.apply(Action::GbaDown(Btn::R1));
        run(&mut a, 60);
    }
    a.apply(Action::Insert);
    run(&mut a, 30);
    a
}

#[test]
fn shutting_the_lid_does_not_put_the_music_player_to_sleep() {
    let d = card();
    let mut a = open_music(d.path());
    assert!(matches!(a.phase(), Phase::Music(_)), "{:?}", a.phase());
    a.apply(Action::LidClose);
    run(&mut a, 30);
    assert!(
        matches!(a.phase(), Phase::Music(_)),
        "the lid put the player to sleep: {:?}",
        a.phase()
    );
    a.apply(Action::LidOpen);
    assert!(matches!(a.phase(), Phase::Music(_)));
}

#[test]
fn the_sleep_the_lid_put_off_comes_when_the_player_is_left_with_the_lid_shut() {
    let d = card();
    let mut a = open_music(d.path());
    a.apply(Action::LidClose);
    run(&mut a, 30);
    a.apply(Action::GbaDown(Btn::B));
    run(&mut a, 120);
    assert!(
        matches!(a.phase(), Phase::Doze { .. }),
        "left with the lid shut it stayed awake: {:?}",
        a.phase()
    );
    a.apply(Action::LidOpen);
    assert!(!matches!(a.phase(), Phase::Doze { .. }));
}

#[test]
fn the_player_that_is_open_never_counts_as_quiet() {
    let d = card();
    let mut a = open_music(d.path());
    a.set_sleep(1, 0);
    let now = a.now();
    a.tick_ms(now + 10 * 60_000);
    assert!(
        matches!(a.phase(), Phase::Music(_)),
        "ten quiet minutes put the player to sleep: {:?}",
        a.phase()
    );
}

#[test]
fn a_game_still_sleeps_with_the_lid() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_power(panel(d.path(), Duration::from_secs(300)).0);
    a.apply(Action::LidClose);
    assert!(matches!(a.phase(), Phase::Doze { .. }));
}
