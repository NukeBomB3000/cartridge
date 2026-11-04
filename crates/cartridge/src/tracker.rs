//! The trackers' feed from the frontend: what the handheld is doing, written to
//! `$RUN/cartridge-activity` for the battery log (`battery.sh`) whenever it changes, and the time
//! a game is played, added to `Config/playtime.ini` while it runs and is not paused.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use cartridge_store::playtime::Playtime;

/// Played time is written out at most this often while a game runs, and when it stops.
const FLUSH_SECS: f32 = 60.0;

pub fn activity_file() -> PathBuf {
    let run = std::env::var_os("AGS_RUN").map_or_else(|| PathBuf::from("/run"), PathBuf::from);
    run.join("cartridge-activity")
}

fn epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[derive(Default)]
pub struct Tracker {
    activity: String,
    /// The game being counted, by `folder/stem`, and whether its session is counted yet.
    game: Option<(String, bool)>,
    pending: f32,
    since_flush: f32,
}

impl Tracker {
    /// One frame of `dt` seconds: `activity` is what the handheld does, `game` the game played
    /// and whether its time counts now (not paused, not asleep).
    pub fn step(&mut self, root: &Path, activity: &str, game: Option<(String, bool)>, dt: f32) {
        if activity != self.activity {
            self.activity = activity.to_string();
            let _ = std::fs::write(activity_file(), format!("{activity}\n"));
        }
        let key = game.as_ref().map(|(k, _)| k.clone());
        if self.game.as_ref().map(|(k, _)| k) != key.as_ref() {
            self.flush(root);
            self.game = key.map(|k| (k, false));
        }
        if let (Some((_, counts)), Some((_, false))) = (&game, &self.game) {
            if *counts {
                // the session counts once the game has really been played
                self.pending += dt;
                if self.pending >= 5.0 {
                    self.flush(root);
                }
                return;
            }
        }
        if game.as_ref().is_some_and(|(_, counts)| *counts) {
            self.pending += dt;
            self.since_flush += dt;
            if self.since_flush >= FLUSH_SECS {
                self.flush(root);
            }
        }
    }

    /// What has been counted, added to the file.
    pub fn flush(&mut self, root: &Path) {
        self.since_flush = 0.0;
        let Some((key, counted)) = &mut self.game else {
            self.pending = 0.0;
            return;
        };
        let secs = self.pending.floor();
        if secs < 1.0 {
            return;
        }
        self.pending -= secs;
        let mut p = Playtime::read(root);
        p.add(key, secs as u64, epoch(), !*counted);
        *counted = true;
        if let Err(e) = p.write(root) {
            eprintln!("cartridge: playtime: {e}");
        }
    }
}

/// The handoff file: the time games run by programs of their own (PSP) were played, a line to a
/// game, `PSP,start,end,path`, which `launch_frontend.sh` writes as the program ends.
pub const HANDOFF_FILE: &str = "Config/playtime-handoff.csv";

/// The times in the handoff file added to the play times, and the file gone.
pub fn merge_handoffs(root: &Path) {
    let file = root.join(HANDOFF_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return;
    };
    let mut p = Playtime::read(root);
    for line in text.lines() {
        let mut f = line.splitn(4, ',');
        let (Some(folder), Some(start), Some(end), Some(path)) =
            (f.next(), f.next(), f.next(), f.next())
        else {
            continue;
        };
        let (Ok(start), Ok(end)) = (start.parse::<i64>(), end.parse::<i64>()) else {
            continue;
        };
        let Some(stem) = Path::new(path).file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if end > start {
            let key = cartridge_store::playtime::game_key(folder, stem);
            p.add(&key, (end - start) as u64, end, true);
        }
    }
    if p.write(root).is_ok() {
        let _ = std::fs::remove_file(file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_played_is_counted_once_as_a_session_and_paused_time_is_not() {
        let dir = std::env::temp_dir().join(format!("tracker-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Config")).unwrap();
        std::env::set_var("AGS_RUN", &dir);
        let mut t = Tracker::default();
        let g = || Some(("GBA/Tetris".to_string(), true));
        for _ in 0..600 {
            t.step(&dir, "game GBA", g(), 0.1);
        }
        for _ in 0..600 {
            t.step(
                &dir,
                "game GBA",
                Some(("GBA/Tetris".to_string(), false)),
                0.1,
            );
        }
        t.step(&dir, "shelf", None, 0.1);
        let p = Playtime::read(&dir);
        let played = p.games["GBA/Tetris"];
        assert!((59..=60).contains(&played.secs), "{played:?}");
        assert_eq!(played.sessions, 1);
        assert_eq!(
            std::fs::read_to_string(dir.join("cartridge-activity")).unwrap(),
            "shelf\n"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_game_another_program_ran_is_added_from_the_handoff_file() {
        let dir = std::env::temp_dir().join(format!("handoff-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Config")).unwrap();
        std::fs::write(
            dir.join(HANDOFF_FILE),
            "PSP,100,700,/mnt/sdcard/Games/PSP/Ridge, Racer.iso\n",
        )
        .unwrap();
        merge_handoffs(&dir);
        let p = Playtime::read(&dir);
        assert_eq!(p.games["PSP/Ridge, Racer"].secs, 600);
        assert!(!dir.join(HANDOFF_FILE).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
