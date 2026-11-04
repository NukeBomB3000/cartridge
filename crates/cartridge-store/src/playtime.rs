//! How long each game has been played, kept in `Config/playtime.ini`, a line to a game:
//! `GBA/Golden Sun = 3600,1793680000,12`, the seconds played, when it was last played (seconds
//! since 1970) and how many times it was started. A game is known by its shelf's folder and its
//! stem, as the label and save files are.

use std::collections::BTreeMap;
use std::path::Path;

pub const PLAYTIME_FILE: &str = "Config/playtime.ini";

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Played {
    pub secs: u64,
    pub last: i64,
    pub sessions: u32,
}

/// Every game's time, by `folder/stem`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playtime {
    pub games: BTreeMap<String, Played>,
}

pub fn game_key(folder: &str, stem: &str) -> String {
    format!("{folder}/{stem}")
}

impl Playtime {
    pub fn parse(text: &str) -> Playtime {
        let mut games = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // the stem may hold an `=`, the figures never do
            let Some((key, figures)) = line.rsplit_once('=') else {
                continue;
            };
            let mut f = figures.split(',').map(str::trim);
            let Some(secs) = f.next().and_then(|s| s.parse().ok()) else {
                continue;
            };
            let last = f.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let sessions = f.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            games.insert(
                key.trim().to_string(),
                Played {
                    secs,
                    last,
                    sessions,
                },
            );
        }
        Playtime { games }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for (key, p) in &self.games {
            out.push_str(&format!("{key} = {},{},{}\n", p.secs, p.last, p.sessions));
        }
        out
    }

    pub fn read(root: &Path) -> Playtime {
        std::fs::read_to_string(root.join(PLAYTIME_FILE))
            .map(|t| Playtime::parse(&t))
            .unwrap_or_default()
    }

    pub fn write(&self, root: &Path) -> std::io::Result<()> {
        crate::atomic_write(&root.join(PLAYTIME_FILE), self.text().as_bytes())
    }

    /// `secs` more played on `key` at `now`; `started` counts a new session.
    pub fn add(&mut self, key: &str, secs: u64, now: i64, started: bool) {
        let p = self.games.entry(key.to_string()).or_default();
        p.secs += secs;
        p.last = now;
        if started {
            p.sessions += 1;
        }
    }

    pub fn total(&self) -> u64 {
        self.games.values().map(|p| p.secs).sum()
    }

    /// The games, most played first.
    pub fn ranked(&self) -> Vec<(&str, Played)> {
        let mut v: Vec<(&str, Played)> = self.games.iter().map(|(k, p)| (k.as_str(), *p)).collect();
        v.sort_by(|a, b| b.1.secs.cmp(&a.1.secs).then(a.0.cmp(b.0)));
        v
    }
}

/// `3h 05m`, `12m`, `40s`: a time played as the tracker prints it.
pub fn played_text(secs: u64) -> String {
    let h = secs / 3600;
    let m = secs % 3600 / 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m")
    } else {
        format!("{secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_back_as_it_was_written() {
        let mut p = Playtime::default();
        p.add("GBA/Golden Sun", 3600, 1793680000, true);
        p.add("GBA/Golden Sun", 60, 1793690000, false);
        p.add("SNES/A = B", 5, 7, true);
        let back = Playtime::parse(&p.text());
        assert_eq!(back, p);
        assert_eq!(
            back.games["GBA/Golden Sun"],
            Played {
                secs: 3660,
                last: 1793690000,
                sessions: 1
            }
        );
        assert_eq!(back.games["SNES/A = B"].secs, 5);
    }

    #[test]
    fn the_most_played_come_first_and_add_up() {
        let p = Playtime::parse("A/a = 10,0,1\nB/b = 300,0,2\n# note\nbroken\n");
        assert_eq!(p.ranked()[0].0, "B/b");
        assert_eq!(p.total(), 310);
    }

    #[test]
    fn times_print_in_hours_minutes_or_seconds() {
        assert_eq!(played_text(40), "40s");
        assert_eq!(played_text(720), "12m");
        assert_eq!(played_text(11100), "3h 05m");
    }
}
