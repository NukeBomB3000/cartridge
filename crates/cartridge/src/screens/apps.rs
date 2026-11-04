//! The apps the Apps shelf's diskettes open that the frontend draws itself: PLAYTIME, the games
//! played longest first, each with its label as an icon, and BATTERY, the charge drawn over the
//! last day or week with what it lost while the handheld was off, and how fast it goes by what
//! the handheld was doing. Each is a modal as About is, one face baked again only when what it
//! shows changes; B goes back to the shelf.

use std::path::{Path, PathBuf};

use cartridge_input::{Action, Btn};
use cartridge_store::apps::App as StoreApp;
use cartridge_store::battery_log::{self, Entry, Event};
use cartridge_store::playtime::{played_text, Playtime};
use cartridge_store::Platform;
use cartridge_ui::kit::layout::{modal_rect, screen_px};
use cartridge_ui::kit::modal::{modal_face, modal_layout};
use cartridge_ui::kit::palette::Palette;
use cartridge_ui::kit::panel::panel_face;
use cartridge_ui::kit::pixel::{quad, text_width, LINE};
use cartridge_ui::kit::row::{row_face, row_rect, Row, ROW_H};
use cartridge_ui::kit::text::text_face;
use cartridge_ui::{Draw, UndoFace};

use crate::app::{App, Phase};
use crate::nav::Dir;
use crate::screens::lone::{fitted, over, Lone};

/// How tall a game's entry is on PLAYTIME: its icon and two lines beside it.
pub const ENTRY_H: u32 = 26;
/// The icon's side, in art pixels.
pub const ICON: u32 = 22;

/// The two spans BATTERY's graph shows, ◀ ▶ between them.
pub const RANGES: [(i64, &str); 2] = [(86_400, "24 HOURS"), (7 * 86_400, "7 DAYS")];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppScreen {
    pub app: StoreApp,
    /// PLAYTIME's lit game; BATTERY's range.
    pub at: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayRow {
    pub title: String,
    pub line: String,
    pub icon: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppView {
    Playtime {
        total: String,
        rows: Vec<PlayRow>,
        lit: usize,
    },
    Battery {
        /// `(seconds before now, percent, charging)`, oldest first, and where the handheld was off
        /// between two of them: true on the point after the gap.
        points: Vec<(i64, u8, bool, bool)>,
        span: i64,
        range: &'static str,
        lines: Vec<(String, String)>,
    },
}

/// The day a time was, as `02.11.`, by the handheld's own clock (it keeps UTC).
fn day(t: i64) -> String {
    let days = t.div_euclid(86_400);
    // civil from days, Howard Hinnant's algorithm
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d:02}.{m:02}.")
}

/// The title a game is shown by: its stem without the tags in brackets.
fn title_of(stem: &str) -> String {
    cartridge_ui::clean_label(stem)
}

pub fn playtime_view(root: &Path, lit: usize) -> AppView {
    let p = Playtime::read(root);
    let rows = p
        .ranked()
        .into_iter()
        .map(|(key, played)| {
            let (folder, stem) = key.split_once('/').unwrap_or(("", key));
            let label = root.join("Labels").join(folder).join(format!("{stem}.png"));
            let system = Platform::ALL
                .into_iter()
                .find(|pl| pl.dir_name() == folder)
                .map_or(folder.to_string(), |pl| pl.dir_name().to_string());
            PlayRow {
                title: title_of(stem),
                line: format!(
                    "{}  {}  {}x  {}",
                    played_text(played.secs),
                    system,
                    played.sessions,
                    day(played.last)
                ),
                icon: label.is_file().then_some(label),
            }
        })
        .collect::<Vec<_>>();
    let lit = lit.min(rows.len().saturating_sub(1));
    AppView::Playtime {
        total: played_text(p.total()),
        rows,
        lit,
    }
}

pub fn battery_view(log: &[Entry], now: i64, range: usize) -> AppView {
    let (span, name) = RANGES[range.min(RANGES.len() - 1)];
    let since = now - span;
    let mut points = Vec::new();
    let mut after_off = false;
    for e in log {
        if e.event == Event::Off {
            after_off = true;
        }
        if e.t < since || e.t > now {
            continue;
        }
        if let Some(p) = e.percent {
            points.push((
                now - e.t,
                p,
                e.charging,
                after_off && e.event == Event::Boot,
            ));
            if e.event == Event::Boot {
                after_off = false;
            }
        }
    }
    let mut lines = Vec::new();
    if let Some(last) = log.last() {
        let v = last.mv.map_or(String::new(), |mv| {
            format!("  {}.{:02} V", mv / 1000, mv % 1000 / 10)
        });
        lines.push((
            "NOW".to_string(),
            format!("{}%{v}", last.percent.map_or("?".into(), |p| p.to_string())),
        ));
    }
    let (on, by) = battery_log::drain(log, since);
    lines.push((
        "ON".to_string(),
        on.map_or("MEASURING".to_string(), |r| format!("-{r:.1}% / HOUR")),
    ));
    match battery_log::off_spans(log).last() {
        Some(s) => lines.push((
            "OFF".to_string(),
            format!(
                "-{}% IN {}  ({:.1}% / DAY)",
                s.percent,
                played_text((s.to - s.from).max(0) as u64),
                s.per_day()
            ),
        )),
        None => lines.push(("OFF".to_string(), "NOT MEASURED YET".to_string())),
    }
    for (activity, rate, hours) in by.into_iter().take(3) {
        lines.push((
            activity.to_uppercase(),
            format!("-{rate:.1}% / HOUR  ({hours:.1} H)"),
        ));
    }
    AppView::Battery {
        points,
        span,
        range: name,
        lines,
    }
}

fn fill(face: &mut UndoFace, [x, y, w, h]: [u32; 4], c: [u8; 3]) {
    for yy in y..(y + h).min(face.h) {
        for xx in x..(x + w).min(face.w) {
            let i = ((yy * face.w + xx) * 4) as usize;
            face.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
}

fn dot(face: &mut UndoFace, x: i32, y: i32, c: [u8; 3]) {
    if x >= 0 && y >= 0 && (x as u32) < face.w && (y as u32) < face.h {
        fill(face, [x as u32, y as u32, 1, 1], c);
    }
}

/// A line from `a` to `b`, every pixel, or every other one when `dashed`.
fn line(face: &mut UndoFace, a: (i32, i32), b: (i32, i32), c: [u8; 3], dashed: bool) {
    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
    for k in 0..=n {
        if dashed && (k / 2) % 2 == 1 {
            continue;
        }
        let x = a.0 + (b.0 - a.0) * k / n;
        let y = a.1 + (b.1 - a.1) * k / n;
        dot(face, x, y, c);
    }
}

/// The modal showing `view`, in `pal`, as big as `modal_rect()`.
pub fn app_face(view: &AppView, pal: &Palette) -> UndoFace {
    let [_, _, w, h] = modal_rect();
    let mut face = modal_face(w, h, pal);
    let [px, py, pw, ph] = modal_layout(w, h, &[1])[0];
    match view {
        AppView::Playtime { total, rows, lit } => {
            let mut panel = panel_face(pw, ph, "PLAYTIME", true, pal);
            let [rx, ry, rw, _] = row_rect(panel.well, 0);
            let head = Row {
                label: "TOTAL",
                value: Some(total),
                ..Row::default()
            };
            over(&mut panel.face, &row_face(rw, &head, pal), rx, ry);
            let [wx, wy, ww, wh] = panel.well;
            let top_y = wy + ROW_H + 2;
            let room = wh.saturating_sub(ROW_H + 2);
            let shown = (room / ENTRY_H).max(1) as usize;
            if rows.is_empty() {
                let note = text_face("NO GAME PLAYED YET", pal.dim);
                over(&mut panel.face, &note, wx + 3, top_y + 4);
            }
            let first = lit.saturating_sub(shown - 1);
            for (i, row) in rows.iter().enumerate().skip(first).take(shown) {
                let y = top_y + (i - first) as u32 * ENTRY_H;
                if i == *lit {
                    fill(&mut panel.face, [wx, y, ww, ENTRY_H - 1], pal.plate);
                }
                let icon = row
                    .icon
                    .as_deref()
                    .and_then(|p| cartridge_ui::cover_picture(p, ICON, ICON));
                match icon {
                    Some(rgba) => over(
                        &mut panel.face,
                        &UndoFace {
                            rgba,
                            w: ICON,
                            h: ICON,
                        },
                        wx + 2,
                        y + 2,
                    ),
                    None => fill(&mut panel.face, [wx + 2, y + 2, ICON, ICON], pal.edge),
                }
                let room = ww.saturating_sub(ICON + 8);
                let ink = if i == *lit { pal.cream } else { pal.label };
                over(
                    &mut panel.face,
                    &text_face(&fitted(&row.title.to_uppercase(), room), ink),
                    wx + ICON + 6,
                    y + 3,
                );
                over(
                    &mut panel.face,
                    &text_face(&fitted(&row.line, room), pal.dim),
                    wx + ICON + 6,
                    y + 3 + LINE + 1,
                );
            }
            over(&mut face, &panel.face, px, py);
        }
        AppView::Battery {
            points,
            span,
            range,
            lines,
        } => {
            let title = format!("BATTERY  {range}");
            let mut panel = panel_face(pw, ph, &title, true, pal);
            let [wx, wy, ww, wh] = panel.well;
            let text_h = lines.len() as u32 * LINE + 4;
            let gh = wh.saturating_sub(text_h + 6);
            let (gx, gy, gw) = (wx + 22, wy + 3, ww.saturating_sub(26));
            // the grid: a line each quarter, the figures beside it
            for q in 0..=4u32 {
                let y = gy + gh - gh * q / 4;
                for x in (gx..gx + gw).step_by(if q == 0 { 1 } else { 3 }) {
                    dot(&mut panel.face, x as i32, y as i32, pal.edge);
                }
                if q % 2 == 0 {
                    let figure = text_face(&format!("{}", q * 25), pal.dim);
                    over(
                        &mut panel.face,
                        &figure,
                        gx.saturating_sub(figure.w + 3),
                        y.saturating_sub(LINE / 2),
                    );
                }
            }
            let at = |ago: i64, p: u8| -> (i32, i32) {
                let x = gx as i64 + (gw as i64 - 1) * (*span - ago) / *span;
                let y = gy as i64 + gh as i64 - gh as i64 * p as i64 / 100;
                (x as i32, y as i32)
            };
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let gap = b.3 || (a.0 - b.0) > 1800;
                let colour = if gap {
                    pal.dim
                } else if b.2 {
                    pal.frame_hi
                } else {
                    pal.cream
                };
                line(&mut panel.face, at(a.0, a.1), at(b.0, b.1), colour, gap);
            }
            if let Some(&(ago, p, _, _)) = points.last() {
                let (x, y) = at(ago, p);
                for d in -1..=1 {
                    dot(&mut panel.face, x + d, y, pal.cream);
                    dot(&mut panel.face, x, y + d, pal.cream);
                }
            }
            if points.is_empty() {
                over(
                    &mut panel.face,
                    &text_face("NOTHING LOGGED YET", pal.dim),
                    gx + 4,
                    gy + 4,
                );
            }
            let ty = gy + gh + 6;
            for (i, (name, value)) in lines.iter().enumerate() {
                let y = ty + i as u32 * LINE;
                over(&mut panel.face, &text_face(name, pal.dim), wx + 3, y);
                let v = text_face(&fitted(value, ww.saturating_sub(80)), pal.label);
                over(&mut panel.face, &v, wx + ww.saturating_sub(v.w + 3), y);
            }
            over(&mut face, &panel.face, px, py);
        }
    }
    let _ = text_width;
    face
}

impl App {
    /// A on a diskette: the app it is opens, or the program it is runs.
    pub(crate) fn open_app(&mut self) {
        let Some(cart) = self.shelf().carts.get(self.shelf().index).cloned() else {
            return;
        };
        let Some(app) = StoreApp::of(&cart.stem) else {
            return;
        };
        match app {
            StoreApp::Playtime | StoreApp::Battery => {
                self.go(Phase::App(AppScreen { app, at: 0 }), Dir::Deeper)
            }
            StoreApp::Files => self.hand_over("files", &cart.rom),
        }
    }

    pub(crate) fn app_input(&mut self, action: Action) {
        let count = match self.app_view() {
            Some(AppView::Playtime { rows, .. }) => rows.len(),
            _ => RANGES.len(),
        };
        let Phase::App(screen) = &mut self.phase else {
            return;
        };
        match (screen.app, action) {
            (_, Action::GbaDown(Btn::B)) | (_, Action::QuickMenu) => {
                self.go(Phase::Shelf, Dir::Back);
            }
            (StoreApp::Playtime, Action::GbaDown(Btn::Down)) => {
                screen.at = (screen.at + 1).min(count.saturating_sub(1));
            }
            (StoreApp::Playtime, Action::GbaDown(Btn::Up)) => {
                screen.at = screen.at.saturating_sub(1);
            }
            (StoreApp::Battery, Action::GbaDown(Btn::Left | Btn::Right)) => {
                screen.at = (screen.at + 1) % RANGES.len();
            }
            _ => {}
        }
    }

    /// What the open app shows, while one is open.
    pub fn app_view(&self) -> Option<AppView> {
        let Phase::App(screen) = &self.phase else {
            return None;
        };
        let root = self.root.as_deref()?;
        Some(match screen.app {
            StoreApp::Playtime => playtime_view(root, screen.at),
            _ => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64);
                // the view changes with the clock only a minute at a time, so it is not baked
                // again every frame
                battery_view(&battery_log::read(root), now - now % 60, screen.at)
            }
        })
    }

    pub fn set_app_modal(&mut self, modal: Lone) {
        self.app_modal = Some(modal);
    }

    pub(crate) fn draw_app(&self, out: &mut Vec<Draw>) {
        if let Some(modal) = &self.app_modal {
            let [x, y, _, _] = modal_rect();
            out.push(quad(
                modal.tex,
                modal.w,
                modal.h,
                screen_px(x),
                screen_px(y),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_written_day_and_month() {
        assert_eq!(day(0), "01.01.");
        assert_eq!(day(1_793_790_083), "04.11.");
    }

    #[test]
    fn the_battery_view_measures_what_the_log_says() {
        let log = battery_log::parse(
            "1000,boot,90,4000,Discharging,\n2000,tick,88,3980,Discharging,shelf\n3000,off,87,3970,Discharging,shelf\n89400,boot,77,3900,Discharging,\n",
        );
        let AppView::Battery { points, lines, .. } = battery_view(&log, 90_000, 1) else {
            panic!()
        };
        assert_eq!(points.len(), 4);
        assert!(points[3].3, "the boot after the off starts a gap");
        assert!(
            lines
                .iter()
                .any(|(n, v)| n == "OFF" && v.starts_with("-10%")),
            "{lines:?}"
        );
    }
}
