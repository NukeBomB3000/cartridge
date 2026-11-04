//! The Apps shelf: the handheld's own programs, each a 3.5" diskette, always there whatever is
//! on the card. A diskette's stem names the app; its `rom` is where the app lives, if it is a
//! program of its own (the file manager), or nowhere for the ones the frontend draws itself.

use std::path::{Path, PathBuf};

use crate::platform::Platform;
use crate::scan::Cart;

/// The apps, by the stem their diskette carries.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum App {
    /// How long each game has been played.
    Playtime,
    /// The battery's log: its charge over time, and what it lost while the handheld was off.
    Battery,
    /// DinguxCommander, the file manager: a program of its own, handed the screen as PPSSPP is.
    Files,
}

impl App {
    pub const ALL: [App; 3] = [App::Playtime, App::Battery, App::Files];

    pub fn stem(self) -> &'static str {
        match self {
            App::Playtime => "Playtime",
            App::Battery => "Battery",
            App::Files => "Files",
        }
    }

    pub fn of(stem: &str) -> Option<App> {
        App::ALL.into_iter().find(|a| a.stem() == stem)
    }

    /// Where the app's program lives on the card, for the ones that are programs of their own.
    pub fn program(self, root: &Path) -> Option<PathBuf> {
        match self {
            App::Files => Some(root.join("System/commander/DinguxCommander")),
            App::Playtime | App::Battery => None,
        }
    }
}

/// The diskettes, on a card cartridge starts from: one with `System/launch_frontend.sh`, which
/// also runs the apps that are programs of their own.
pub fn carts(root: &Path) -> Vec<Cart> {
    if !root.join("System/launch_frontend.sh").is_file() {
        return Vec::new();
    }
    App::ALL
        .into_iter()
        .map(|app| Cart {
            platform: Platform::Apps,
            stem: app.stem().to_string(),
            rom: app
                .program(root)
                .unwrap_or_else(|| root.join("System").join(app.stem())),
            label: None,
            title: app.stem().to_string(),
            code: String::new(),
            shell: None,
        })
        .collect()
}
