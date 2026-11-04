//! The battery tracker's log, `Config/battery.csv`, read back: a line at boot, every few minutes
//! and as the handheld powers off (`epoch,event,percent,millivolts,status,activity`), and what
//! the battery app reads from it: how fast the charge goes while the handheld is on, by what it
//! was doing, and what it lost while it was off.

use std::path::Path;

pub const BATTERY_LOG: &str = "Config/battery.csv";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub t: i64,
    pub event: Event,
    pub percent: Option<u8>,
    pub mv: Option<u32>,
    /// On the charger: charging, or full.
    pub charging: bool,
    pub activity: String,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Boot,
    Tick,
    Off,
}

pub fn parse(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = text
        .lines()
        .filter_map(|line| {
            let mut f = line.splitn(6, ',');
            let t = f.next()?.trim().parse().ok()?;
            let event = match f.next()?.trim() {
                "boot" => Event::Boot,
                "tick" => Event::Tick,
                "off" => Event::Off,
                _ => return None,
            };
            let percent = f.next().and_then(|s| s.trim().parse().ok());
            let mv = f.next().and_then(|s| s.trim().parse().ok());
            let status = f.next().unwrap_or("").trim();
            let charging = matches!(status, "Charging" | "Full");
            let activity = f.next().unwrap_or("").trim().to_string();
            Some(Entry {
                t,
                event,
                percent,
                mv,
                charging,
                activity,
            })
        })
        .collect();
    // a clock set late (no network time yet) can put lines out of order
    out.sort_by_key(|e| e.t);
    out
}

pub fn read(root: &Path) -> Vec<Entry> {
    std::fs::read_to_string(root.join(BATTERY_LOG))
        .map(|t| parse(&t))
        .unwrap_or_default()
}

/// What was lost over one time the handheld was off: from its `off` line to the next boot's.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct OffSpan {
    pub from: i64,
    pub to: i64,
    pub percent: i32,
    pub mv: i32,
}

impl OffSpan {
    /// The loss as percent a day.
    pub fn per_day(&self) -> f32 {
        let days = (self.to - self.from) as f32 / 86_400.0;
        if days <= 0.0 {
            0.0
        } else {
            self.percent as f32 / days
        }
    }
}

/// Every time the handheld was off and not charged meanwhile: an `off` line followed by a boot
/// line, the boot's charge no higher than the off's.
pub fn off_spans(log: &[Entry]) -> Vec<OffSpan> {
    log.windows(2)
        .filter_map(|w| {
            let (off, boot) = (&w[0], &w[1]);
            if off.event != Event::Off || boot.event != Event::Boot || boot.charging {
                return None;
            }
            let (Some(a), Some(b)) = (off.percent, boot.percent) else {
                return None;
            };
            if b > a {
                return None;
            }
            Some(OffSpan {
                from: off.t,
                to: boot.t,
                percent: a as i32 - b as i32,
                mv: off.mv.zip(boot.mv).map_or(0, |(a, b)| a as i32 - b as i32),
            })
        })
        .collect()
}

/// How fast the charge went while the handheld was on and off the charger, in percent an hour,
/// over the lines since `since`, and by what it was doing: `(activity, percent an hour, hours)`,
/// the busiest first.
pub fn drain(log: &[Entry], since: i64) -> (Option<f32>, Vec<(String, f32, f32)>) {
    let mut by: Vec<(String, f32, f32)> = Vec::new();
    let (mut lost, mut secs) = (0.0f32, 0.0f32);
    for w in log.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if a.t < since || b.event != Event::Tick || a.event == Event::Off {
            continue;
        }
        if a.charging || b.charging {
            continue;
        }
        let (Some(pa), Some(pb)) = (a.percent, b.percent) else {
            continue;
        };
        let dt = (b.t - a.t) as f32;
        // a gap over half an hour is not one tick to the next: the frontend was not running
        if dt <= 0.0 || dt > 1800.0 {
            continue;
        }
        let drop = pa as f32 - pb as f32;
        lost += drop;
        secs += dt;
        let name = if a.activity.is_empty() {
            "shelf".to_string()
        } else {
            a.activity.clone()
        };
        match by.iter_mut().find(|(n, _, _)| *n == name) {
            Some(e) => {
                e.1 += drop;
                e.2 += dt;
            }
            None => by.push((name, drop, dt)),
        }
    }
    let rate = |drop: f32, secs: f32| drop / (secs / 3600.0);
    let all = (secs >= 1800.0).then(|| rate(lost, secs));
    let mut by: Vec<(String, f32, f32)> = by
        .into_iter()
        .filter(|(_, _, s)| *s >= 600.0)
        .map(|(n, d, s)| (n, rate(d, s), s / 3600.0))
        .collect();
    by.sort_by(|a, b| b.1.total_cmp(&a.1));
    (all, by)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
1000,boot,90,4000,Discharging,
1300,tick,89,3990,Discharging,shelf
1600,tick,88,3980,Discharging,game GBA
1900,tick,86,3960,Discharging,game GBA
2200,tick,84,3950,Discharging,game GBA
2500,tick,82,3940,Discharging,game GBA
2600,off,82,3940,Discharging,shelf
88999,boot,72,3870,Discharging,
89300,tick,72,3870,Discharging,shelf
";

    #[test]
    fn the_loss_while_off_runs_from_the_off_line_to_the_next_boot() {
        let spans = off_spans(&parse(LOG));
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].percent, 10);
        assert_eq!(spans[0].mv, 70);
        assert!(
            (spans[0].per_day() - 10.0).abs() < 0.1,
            "{}",
            spans[0].per_day()
        );
    }

    #[test]
    fn the_drain_on_counts_ticks_only_and_splits_by_activity() {
        let (all, by) = drain(&parse(LOG), 0);
        // 8 percent over 1500 seconds of ticks, and none over the 301 after the boot: 16 an hour
        assert!((all.unwrap() - 16.0).abs() < 0.1, "{all:?}");
        assert_eq!(by[0].0, "game GBA");
        assert!((by[0].1 - 24.0).abs() < 0.1, "{by:?}");
    }

    #[test]
    fn a_boot_on_the_charger_is_no_loss() {
        let log = parse("1,off,50,3800,Discharging,\n9,boot,60,3900,Charging,\n");
        assert!(off_spans(&log).is_empty());
    }
}
