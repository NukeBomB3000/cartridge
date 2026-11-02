//! What is kept of each Bluetooth gamepad, by the address it connects with: which player it is,
//! and which way round its face buttons are read. Kept in `Config/pads.ini`, a line to a pad,
//! `e4:17:d8:72:80:7e = 2,xbox`, so the setting is there each time the pad connects again.

use std::path::Path;

pub const PADS_FILE: &str = "Config/pads.ini";

/// Which player a pad plays as.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum PadPlayer {
    /// As the pads connected say: alone it is the second player, the handheld being the first;
    /// among several the first to connect is the first player, and the rest the second.
    #[default]
    Auto,
    /// The first player, as the handheld's own buttons are.
    One,
    Two,
}

impl PadPlayer {
    pub const ALL: [PadPlayer; 3] = [PadPlayer::Auto, PadPlayer::One, PadPlayer::Two];

    pub fn key(self) -> &'static str {
        match self {
            PadPlayer::Auto => "auto",
            PadPlayer::One => "1",
            PadPlayer::Two => "2",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PadPlayer::Auto => "AUTO",
            PadPlayer::One => "PLAYER 1",
            PadPlayer::Two => "PLAYER 2",
        }
    }

    fn parse(word: &str) -> Option<PadPlayer> {
        PadPlayer::ALL.into_iter().find(|p| p.key() == word)
    }

    /// The next, or the one before, round the three.
    pub fn step(self, forward: bool) -> PadPlayer {
        let at = PadPlayer::ALL.iter().position(|p| *p == self).unwrap_or(0);
        let n = PadPlayer::ALL.len();
        PadPlayer::ALL[(at + if forward { 1 } else { n - 1 }) % n]
    }
}

/// How a pad's four face buttons are read.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum PadLayout {
    /// By where they are, as on the handheld and a Nintendo pad: the one on the right is A, the
    /// lower one B, the upper one X and the left one Y.
    #[default]
    Nintendo,
    /// By what they are called on an Xbox pad: the lower one is A, the right one B, the left one
    /// X and the upper one Y.
    Xbox,
}

impl PadLayout {
    pub fn key(self) -> &'static str {
        match self {
            PadLayout::Nintendo => "nintendo",
            PadLayout::Xbox => "xbox",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PadLayout::Nintendo => "NINTENDO",
            PadLayout::Xbox => "XBOX",
        }
    }

    fn parse(word: &str) -> Option<PadLayout> {
        [PadLayout::Nintendo, PadLayout::Xbox]
            .into_iter()
            .find(|l| l.key() == word)
    }

    pub fn toggled(self) -> PadLayout {
        match self {
            PadLayout::Nintendo => PadLayout::Xbox,
            PadLayout::Xbox => PadLayout::Nintendo,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct PadSetting {
    pub player: PadPlayer,
    pub layout: PadLayout,
}

impl PadSetting {
    fn text(self) -> String {
        format!("{},{}", self.player.key(), self.layout.key())
    }

    /// A line's value, `2,xbox`: a part that is not understood is left at its default.
    fn parse(value: &str) -> PadSetting {
        let (player, layout) = value.split_once(',').unwrap_or((value, ""));
        PadSetting {
            player: PadPlayer::parse(player.trim()).unwrap_or_default(),
            layout: PadLayout::parse(layout.trim()).unwrap_or_default(),
        }
    }
}

/// The key a pad is kept under: its address, in lower case.
pub fn key_of(mac: &str) -> String {
    mac.trim().to_ascii_lowercase()
}

/// What is kept of the pad at `mac`: the defaults for one that has none.
pub fn read(root: &Path, mac: &str) -> PadSetting {
    crate::ini::value(root, PADS_FILE, &key_of(mac))
        .map(|v| PadSetting::parse(&v))
        .unwrap_or_default()
}

/// Keeps `setting` for the pad at `mac`; a pad set back to the defaults has no line.
pub fn write(root: &Path, mac: &str, setting: PadSetting) -> std::io::Result<()> {
    if setting == PadSetting::default() {
        return crate::ini::remove(root, PADS_FILE, &key_of(mac));
    }
    crate::ini::write(root, PADS_FILE, &key_of(mac), &setting.text())
}

/// When the file was last written, for those that read it again once it has changed.
pub fn stamp(root: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(root.join(PADS_FILE))
        .and_then(|m| m.modified())
        .ok()
}
