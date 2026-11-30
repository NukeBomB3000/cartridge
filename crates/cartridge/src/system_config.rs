//! A system's settings, opened with SELECT on a shelf: everything a system's games are played
//! with, in one place, for every game of that system: the core they are played on, the
//! picture's size, the screen look and how much power the handheld spends on them. Where the system has cores, they are the open cart's (`card_rows`): its board
//! picks the core and the rows under it hold the rest; a system with none (PSP) has them on the
//! lone SYSTEM screen.

use std::path::Path;

use cartridge_gfx::Look;
use cartridge_input::{Action, Btn};
use cartridge_store::{Core, GbColors, Platform};

use crate::list_view::{LegendHint, ListView, RowLabel, RowValue, ViewRow};
use crate::video_mode::VideoMode;

pub const PERFORMANCE_FILE: &str = "Config/performance.ini";

/// How much the handheld spends on a system's games: its clocks' floors a step under the
/// system's own or over it, and over it the CPU let run at its top too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Performance {
    Eco,
    #[default]
    Normal,
    Max,
}

impl Performance {
    pub const ALL: [Performance; 3] = [Performance::Eco, Performance::Normal, Performance::Max];

    pub fn as_str(self) -> &'static str {
        match self {
            Performance::Eco => "eco",
            Performance::Normal => "normal",
            Performance::Max => "max",
        }
    }

    pub fn parse(s: &str) -> Option<Performance> {
        Performance::ALL
            .into_iter()
            .find(|p| p.as_str() == s.trim().to_ascii_lowercase())
    }

    pub fn text(self) -> &'static str {
        match self {
            Performance::Eco => "ECO",
            Performance::Normal => "NORMAL",
            Performance::Max => "MAX",
        }
    }

    /// The floors' step for a system whose own is `step`.
    pub fn floor_step(self, step: u8) -> u8 {
        match self {
            Performance::Eco => step.saturating_sub(1),
            Performance::Normal => step,
            Performance::Max => (step + 1).min(cartridge_power::FLOOR_TOP),
        }
    }

    /// The CPU's cap for a system whose own is `khz`: none at all at Max.
    pub fn cpu_khz(self, khz: Option<u32>) -> Option<u32> {
        match self {
            Performance::Max => None,
            _ => khz,
        }
    }
}

/// How much the handheld spends on `platform`'s games, as the card keeps it.
pub fn performance_for(root: &Path, platform: Platform) -> Performance {
    cartridge_store::ini::value(root, PERFORMANCE_FILE, platform.dir_name())
        .as_deref()
        .and_then(Performance::parse)
        .unwrap_or_default()
}

pub fn write_performance(root: &Path, platform: Platform, p: Performance) -> std::io::Result<()> {
    cartridge_store::ini::write(root, PERFORMANCE_FILE, platform.dir_name(), p.as_str())
}

/// A row of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Core,
    Picture,
    Look,
    /// A handheld's colours as its LCD showed them.
    Colour,
    /// Each frame blended with the last, as an LCD blurred or a TV's phosphor lingered.
    Ghosting,
    /// The colours a Game Boy only game is drawn in.
    Palette,
    Performance,
}

/// The rows `platform` has: a core only where it has more than one, a look only where it has
/// any, and its picture's size and its power for any game system.
pub fn rows_for(platform: Platform) -> Vec<Row> {
    let mut rows = Vec::new();
    if Core::for_platform(platform).len() > 1 {
        rows.push(Row::Core);
    }
    if is_game_system(platform) {
        rows.push(Row::Picture);
    }
    if crate::shader::looks_for(platform).len() > 1 {
        rows.push(Row::Look);
    }
    if platform.colour_correction() {
        rows.push(Row::Colour);
    }
    if has_ghosting(platform) {
        rows.push(Row::Ghosting);
    }
    if platform == Platform::Gb {
        rows.push(Row::Palette);
    }
    if is_game_system(platform) {
        rows.push(Row::Performance);
    }
    rows
}

/// The rows under the open cart's board: `platform`'s rows but the core, which the board picks.
pub fn card_rows(platform: Platform) -> Vec<Row> {
    rows_for(platform)
        .into_iter()
        .filter(|row| *row != Row::Core)
        .collect()
}

/// How many of the card's rows show under the board at least: as many as a screen 480 tall has
/// room for. A taller one shows more (`card_shown`).
pub const CARD_SHOWN: usize = 3;

/// How many of the card's rows a screen `screen_h` pixels tall shows under the board: as many
/// as fit between the board and the bar, `CARD_SHOWN` at the least.
pub fn card_shown(screen_h: u32) -> usize {
    use cartridge_ui::kit::row::ROW_H;
    let px = cartridge_ui::SPRITE_PX as f32;
    let board_bottom = cartridge_ui::board_y() + (cartridge_ui::BOARD_H as f32) * px;
    let bar = cartridge_ui::kit::bar::BarLayout::top(screen_h);
    // the gap over the rows and the well's room round them, in art pixels
    let room = ((bar - board_bottom) / px) as i32 - 2 - 4 - 2;
    ((room.max(0) as u32 / ROW_H) as usize).max(CARD_SHOWN)
}

/// The open cart's settings: where the cursor is, 0 on the board and the rows after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub platform: Platform,
    pub sel: usize,
}

impl Card {
    pub fn new(platform: Platform) -> Card {
        Card { platform, sel: 0 }
    }

    pub fn on_board(&self) -> bool {
        self.sel == 0
    }

    /// The rows under the board.
    pub fn rows(&self) -> Vec<Row> {
        card_rows(self.platform)
    }

    /// Up and Down round the board and the rows; Left, Right and A on a row change it, as on the
    /// SYSTEM screen. The board's own keys are the picker's.
    pub fn input(&mut self, now: Values, action: Action) -> Outcome {
        let n = self.rows().len() + 1;
        match action {
            Action::GbaDown(Btn::Up) => {
                self.sel = (self.sel + n - 1) % n;
                return Outcome::Stay;
            }
            Action::GbaDown(Btn::Down) => {
                self.sel = (self.sel + 1) % n;
                return Outcome::Stay;
            }
            _ => {}
        }
        if self.on_board() {
            return Outcome::Stay;
        }
        let mut screen = SystemScreen {
            platform: self.platform,
            sel: self.sel - 1,
            on_card: true,
        };
        screen.input(now, action)
    }

    /// The rows in sight: `shown` of them, scrolled so the lit one is among them, lit unless the
    /// cursor is on the board.
    pub fn view(&self, now: Values, shown: usize) -> ListView {
        let screen = SystemScreen {
            platform: self.platform,
            sel: self.sel.saturating_sub(1),
            on_card: true,
        };
        let mut view = screen.view(now);
        let n = view.rows.len();
        let lit = (!self.on_board()).then(|| self.sel - 1);
        let first = lit.map_or(0, |i| {
            (i + 1)
                .saturating_sub(shown.saturating_sub(1))
                .min(n.saturating_sub(shown))
        });
        view.rows = view.rows.into_iter().skip(first).take(shown).collect();
        view.lit = lit.map(|i| i - first);
        view.status.clear();
        view
    }
}

/// A system whose frames can be blended: a handheld's LCD (lcd_ghosting) or a TV's phosphor
/// (tv_ghosting), the one setting shared by all the systems of each kind.
pub fn has_ghosting(platform: Platform) -> bool {
    platform.lcd_ghosting()
        || matches!(
            platform,
            Platform::Snes | Platform::Nes | Platform::Md | Platform::Sms | Platform::Pce | Platform::Ps1
        )
}

/// A system of games, rather than of songs, films, pictures, books or apps.
pub fn is_game_system(platform: Platform) -> bool {
    !matches!(
        platform,
        Platform::Music | Platform::Video | Platform::Pictures | Platform::Books | Platform::Apps
    )
}

/// What the screen shows a value of: the system's settings now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    pub core: Core,
    pub picture: VideoMode,
    pub look: Look,
    pub colour: bool,
    pub ghosting: bool,
    pub palette: GbColors,
    pub performance: Performance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemScreen {
    pub platform: Platform,
    pub sel: usize,
    /// Its rows are the open cart's, under the board that picks the core.
    pub on_card: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Close,
    Core(Core),
    Picture(VideoMode),
    Look(Look),
    Colour(bool),
    Ghosting(bool),
    Palette(GbColors),
    Performance(Performance),
}

/// The value after or before `at` among `all`, round from either end.
fn step<T: Copy + PartialEq>(all: &[T], at: T, forward: bool) -> T {
    let i = all.iter().position(|v| *v == at).unwrap_or(0);
    let n = all.len();
    all[if forward { (i + 1) % n } else { (i + n - 1) % n }]
}

pub fn picture_text(mode: VideoMode) -> &'static str {
    match mode {
        VideoMode::Actual => "ORIGINAL",
        VideoMode::Aspect => "ASPECT",
        VideoMode::Stretch => "FULL",
    }
}

impl SystemScreen {
    pub fn new(platform: Platform) -> SystemScreen {
        SystemScreen {
            platform,
            sel: 0,
            on_card: false,
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        if self.on_card {
            card_rows(self.platform)
        } else {
            rows_for(self.platform)
        }
    }

    pub fn input(&mut self, now: Values, action: Action) -> Outcome {
        let rows = self.rows();
        let row = rows[self.sel.min(rows.len() - 1)];
        let forward = match action {
            Action::GbaDown(Btn::B) | Action::SelectTap | Action::QuickMenu => {
                return Outcome::Close
            }
            Action::GbaDown(Btn::Up) => {
                self.sel = (self.sel + rows.len() - 1) % rows.len();
                return Outcome::Stay;
            }
            Action::GbaDown(Btn::Down) => {
                self.sel = (self.sel + 1) % rows.len();
                return Outcome::Stay;
            }
            Action::GbaDown(Btn::Left) => false,
            Action::GbaDown(Btn::Right | Btn::A) => true,
            _ => return Outcome::Stay,
        };
        let p = self.platform;
        match row {
            Row::Core => Outcome::Core(step(Core::for_platform(p), now.core, forward)),
            Row::Picture => Outcome::Picture(step(
                &[VideoMode::Actual, VideoMode::Aspect, VideoMode::Stretch],
                now.picture,
                forward,
            )),
            Row::Look => Outcome::Look(step(crate::shader::looks_for(p), now.look, forward)),
            Row::Colour => Outcome::Colour(!now.colour),
            Row::Ghosting => Outcome::Ghosting(!now.ghosting),
            Row::Palette => Outcome::Palette(if forward {
                now.palette.next()
            } else {
                now.palette.prev()
            }),
            Row::Performance => {
                Outcome::Performance(step(&Performance::ALL, now.performance, forward))
            }
        }
    }

    pub fn view(&self, now: Values) -> ListView {
        let rows = self.rows();
        let view_rows = rows
            .iter()
            .map(|row| {
                let (label, value) = match row {
                    Row::Core => ("Core", Some(RowValue::Picked(now.core.name().to_string()))),
                    Row::Picture => ("Picture", Some(RowValue::Choice(picture_text(now.picture)))),
                    Row::Look => (
                        "Look",
                        Some(RowValue::Picked(now.look.as_str().to_ascii_uppercase())),
                    ),
                    Row::Colour => ("Colour Correction", Some(RowValue::Setting(now.colour))),
                    Row::Ghosting => ("Ghosting", Some(RowValue::Setting(now.ghosting))),
                    Row::Palette => (
                        "Palette",
                        Some(RowValue::Picked(now.palette.label().to_uppercase())),
                    ),
                    Row::Performance => {
                        ("Performance", Some(RowValue::Choice(now.performance.text())))
                    }
                };
                ViewRow {
                    label: RowLabel::Setting(label),
                    value,
                    dim: false,
                }
            })
            .collect();
        ListView {
            rows: view_rows,
            lit: Some(self.sel.min(rows.len() - 1)),
            status: vec![self.platform.name().to_uppercase()],
            legend: vec![LegendHint::Back, LegendHint::Change],
        }
    }
}
