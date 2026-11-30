//! A system's settings, opened with SELECT on a shelf: the open cart, its board picking the
//! core and the rows under it, or for a system with no core the SYSTEM screen, a lone panel with
//! the system's rows and its name under them.

use cartridge_input::Action;
use cartridge_ui::kit::palette::Palette;
use cartridge_ui::kit::panel::panel_face;
use cartridge_ui::kit::row::panel_height;
use cartridge_ui::{Draw, UndoFace};

use crate::app::{App, Phase};
use crate::list_view::ListView;
use crate::nav::Dir;
use crate::screens::lone::{hold, notes, notes_height, rows_height, Lone, NOTE_GAP};
use crate::system_config::{performance_for, Outcome, SystemScreen, Values};

/// How wide the panel is, in art pixels.
pub const WIDTH: u32 = 240;

/// The panel's title.
pub const TITLE: &str = "SYSTEM";

/// The SYSTEM panel holding `view`'s rows and note, in `pal`.
pub fn system_face(view: &ListView, pal: &Palette) -> UndoFace {
    let content = rows_height(view.rows.len()) + notes_height(view.status.len());
    let mut panel = panel_face(WIDTH, panel_height(content), TITLE, true, pal);
    hold(&mut panel, &view.rows, view.lit, pal);
    notes(
        &mut panel,
        &view.status,
        rows_height(view.rows.len()) + NOTE_GAP,
        pal,
    );
    panel.face
}

/// How wide the rows under the open cart's board are, in art pixels: as wide as the board.
pub const CARD_W: u32 = cartridge_ui::BOARD_W;

/// The rows under the open cart's board on a well of their own, as tall as the rows in sight.
pub fn card_face(view: &ListView, pal: &Palette) -> UndoFace {
    use cartridge_ui::kit::row::{row_face, row_width, ROW_H};
    const PAD: u32 = 2;
    let h = view.rows.len().max(1) as u32 * ROW_H + 2 * PAD;
    let mut face = UndoFace {
        rgba: [pal.well[0], pal.well[1], pal.well[2], 0xff].repeat((CARD_W * h) as usize),
        w: CARD_W,
        h,
    };
    let well = CARD_W - 2 * PAD;
    for (i, row) in view.rows.iter().enumerate() {
        let words = crate::screens::lone::Words::of(row);
        let lit = view.lit == Some(i);
        let row = row_face(row_width(well), &words.row(lit), pal);
        crate::screens::lone::over(&mut face, &row, PAD - 1, PAD + i as u32 * ROW_H);
    }
    face
}

impl App {
    /// SELECT on a shelf: the cart opened over its system's settings, or the SYSTEM screen for a
    /// system with no core. Songs, films and the like have no settings, and SELECT does nothing.
    pub(crate) fn open_system(&mut self) {
        let platform = self.shelf_system();
        if crate::system_config::is_game_system(platform) {
            if self.open_core_picker(0) {
                return;
            }
            self.go(Phase::System(SystemScreen::new(platform)), Dir::Deeper);
        }
    }

    /// The lone SYSTEM screen of the shelf's system, as SELECT opens it for a system with no
    /// core to pick.
    pub fn open_system_screen(&mut self) {
        let platform = self.shelf_system();
        self.go(Phase::System(SystemScreen::new(platform)), Dir::Deeper);
    }

    /// The system the shelf is on: its cart's, or the shelf's own when it has none.
    pub(crate) fn shelf_system(&self) -> cartridge_store::Platform {
        self.shelf()
            .carts
            .get(self.shelf().index)
            .map_or(self.shelves[self.shelf_at].0, |c| c.platform)
    }

    fn system_values(&self, platform: cartridge_store::Platform) -> Option<Values> {
        let root = self.root.as_deref()?;
        Some(Values {
            core: cartridge_store::system_core(root, platform),
            picture: crate::video_mode::video_mode_for(root, platform),
            look: crate::shader::shader_for(root, platform),
            colour: self.state.colour_correction,
            ghosting: if platform.lcd_ghosting() {
                self.state.lcd_ghosting
            } else {
                self.state.tv_ghosting
            },
            palette: self.state.gb_palette,
            performance: performance_for(root, platform),
        })
    }

    pub(crate) fn system_input(&mut self, action: Action) {
        let Phase::System(screen) = &self.phase else {
            return;
        };
        let platform = screen.platform;
        let (Some(now), Some(root)) = (self.system_values(platform), self.root.clone()) else {
            return self.go(Phase::Shelf, Dir::Back);
        };
        let Phase::System(screen) = &mut self.phase else {
            return;
        };
        match screen.input(now, action) {
            Outcome::Stay => {}
            Outcome::Close => self.go(Phase::Shelf, Dir::Back),
            outcome => self.keep_system(&root, platform, outcome),
        }
    }

    /// A key on the rows under the open cart's board.
    pub(crate) fn card_input(&mut self, action: Action) {
        let Some(card) = self.card else {
            return;
        };
        let platform = card.platform;
        let (Some(now), Some(root)) = (self.system_values(platform), self.root.clone()) else {
            return;
        };
        let Some(card) = &mut self.card else {
            return;
        };
        match card.input(now, action) {
            Outcome::Stay | Outcome::Close => {}
            outcome => self.keep_system(&root, platform, outcome),
        }
    }

    /// The rows under the open cart's board in sight, while it is open.
    pub fn card_view(&self) -> Option<ListView> {
        let card = self.card?;
        let shown = crate::system_config::card_shown(cartridge_gfx::out_h());
        self.system_values(card.platform).map(|now| card.view(now, shown))
    }

    pub fn set_card_panel(&mut self, panel: Lone) {
        self.card_panel = Some(panel);
    }

    /// A system's setting changed to `outcome`, kept for `platform`.
    fn keep_system(&mut self, root: &std::path::Path, platform: cartridge_store::Platform, outcome: Outcome) {
        let kept = match outcome {
            Outcome::Stay | Outcome::Close => Ok(()),
            Outcome::Core(core) => cartridge_store::write_system_core(root, platform, core),
            Outcome::Picture(mode) => {
                if self.platform == platform {
                    self.video_mode = mode;
                }
                crate::video_mode::write_video_mode(root, platform, mode)
            }
            Outcome::Look(look) => {
                if self.platform == platform {
                    self.look = look;
                }
                crate::shader::write_shader(root, platform, look)
            }
            Outcome::Colour(on) => {
                self.state.colour_correction = on;
                self.persist();
                Ok(())
            }
            Outcome::Ghosting(on) => {
                if platform.lcd_ghosting() {
                    self.state.lcd_ghosting = on;
                } else {
                    self.state.tv_ghosting = on;
                }
                self.persist();
                Ok(())
            }
            Outcome::Palette(colours) => {
                self.state.gb_palette = colours;
                self.persist();
                Ok(())
            }
            Outcome::Performance(p) => {
                if self.platform == platform {
                    self.performance = p;
                }
                crate::system_config::write_performance(root, platform, p)
            }
        };
        if let Err(e) = kept {
            eprintln!("cartridge: system settings: {e}");
        }
    }

    /// The SYSTEM screen's list, while it is open.
    pub fn system_view(&self) -> Option<ListView> {
        let Phase::System(screen) = &self.phase else {
            return None;
        };
        self.system_values(screen.platform).map(|now| screen.view(now))
    }

    pub fn set_system_panel(&mut self, panel: Lone) {
        self.system_panel = Some(panel);
    }

    pub(crate) fn draw_system_screen(&self, out: &mut Vec<Draw>) {
        if let Some(panel) = &self.system_panel {
            panel.draw(out);
        }
    }
}
