use std::collections::HashMap;
use std::path::Path;

use crate::Platform;

pub const SELECTED_CORE_FILE: &str = "Config/selected_core.ini";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Core {
    #[default]
    Mgba,
    Gpsp,
    Snes9x,
    Supafaust,
    PcsxRearmed,
    PceFast,
    Fceumm,
    GenesisPlusGx,
    /// SwanStation, the libretro DuckStation, for the PlayStation beside PCSX-ReARMed.
    Swanstation,
    /// DSperate, for the Nintendo DS.
    Dsperate,
    /// Gambatte, for the Game Boy and Game Boy Color: lighter than mGBA, whose link mode it lacks.
    Gambatte,
}

impl Core {
    pub const ALL: [Core; 11] = [
        Core::Mgba,
        Core::Gpsp,
        Core::Snes9x,
        Core::Supafaust,
        Core::PcsxRearmed,
        Core::PceFast,
        Core::Fceumm,
        Core::GenesisPlusGx,
        Core::Swanstation,
        Core::Dsperate,
        Core::Gambatte,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Core::Mgba => "mgba",
            Core::Gpsp => "gpsp",
            Core::Snes9x => "snes9x",
            Core::Supafaust => "supafaust",
            Core::PcsxRearmed => "pcsx_rearmed",
            Core::PceFast => "pce_fast",
            Core::Fceumm => "fceumm",
            Core::GenesisPlusGx => "genesis_plus_gx",
            Core::Swanstation => "swanstation",
            Core::Dsperate => "dsperate",
            Core::Gambatte => "gambatte",
        }
    }

    /// The libretro name its library is built under, `<name>_libretro.so`.
    pub fn library(&self) -> &'static str {
        match self {
            Core::Supafaust => "mednafen_supafaust",
            Core::PceFast => "mednafen_pce_fast",
            other => other.as_str(),
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// The core's name as its chip in the core picker wears it, in its own case: as long as the
    /// chip has room for, six letters at most, so Supafaust is Faust, FCEUmm is FCEU and Genesis Plus GX
    /// is GPGX.
    pub fn text(self) -> &'static str {
        match self {
            Core::Mgba => "mGBA",
            Core::Gpsp => "gpSP",
            Core::Snes9x => "Snes9x",
            Core::Supafaust => "Faust",
            Core::PcsxRearmed => "PCSX",
            Core::PceFast => "PCE",
            Core::Fceumm => "FCEU",
            Core::GenesisPlusGx => "GPGX",
            Core::Swanstation => "Swan",
            Core::Dsperate => "DSpr",
            Core::Gambatte => "Gmbt",
        }
    }

    /// The core's whole name, in its own case, as About credits it.
    pub fn name(self) -> &'static str {
        match self {
            Core::Mgba => "mGBA",
            Core::Gpsp => "gpSP",
            Core::Snes9x => "Snes9x",
            Core::Supafaust => "Supafaust",
            Core::PcsxRearmed => "PCSX-ReARMed",
            Core::PceFast => "Beetle PCE Fast",
            Core::Fceumm => "FCEUmm",
            Core::GenesisPlusGx => "Genesis Plus GX",
            Core::Swanstation => "SwanStation",
            Core::Dsperate => "DSperate",
            Core::Gambatte => "Gambatte",
        }
    }

    pub fn parse(s: &str) -> Option<Core> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mgba" => Some(Core::Mgba),
            "gpsp" => Some(Core::Gpsp),
            "snes9x" => Some(Core::Snes9x),
            "supafaust" => Some(Core::Supafaust),
            "pcsx_rearmed" => Some(Core::PcsxRearmed),
            "pce_fast" => Some(Core::PceFast),
            "fceumm" => Some(Core::Fceumm),
            "genesis_plus_gx" => Some(Core::GenesisPlusGx),
            "swanstation" => Some(Core::Swanstation),
            "dsperate" => Some(Core::Dsperate),
            "gambatte" => Some(Core::Gambatte),
            _ => None,
        }
    }

    pub fn runs(self, platform: Platform) -> bool {
        Core::for_platform(platform).contains(&self)
    }

    /// The cores that run `platform`, the default first, in the order the core picker's
    /// sockets show them.
    pub fn for_platform(platform: Platform) -> &'static [Core] {
        match platform {
            Platform::Gba => &[Core::Mgba, Core::Gpsp],
            // Gambatte first: it runs a Game Boy game in about half mGBA's time, so the battery
            // lasts; mGBA beside it for link play
            Platform::Gb | Platform::Gbc => &[Core::Gambatte, Core::Mgba],
            Platform::Snes => &[Core::Snes9x, Core::Supafaust],
            Platform::Ps1 => &[Core::PcsxRearmed, Core::Swanstation],
            Platform::Pce => &[Core::PceFast],
            Platform::Nes => &[Core::Fceumm],
            Platform::Md | Platform::Gg | Platform::Sms => &[Core::GenesisPlusGx],
            Platform::Nds => &[Core::Dsperate],
            // songs are decoded by the player, not by a core
            // PPSSPP is a program of its own, which System/psp.sh runs
            Platform::Psp => &[],
            Platform::Music
            | Platform::Video
            | Platform::Pictures
            | Platform::Books
            | Platform::Apps => &[],
        }
    }

    pub fn default_for(platform: Platform) -> Core {
        Core::for_platform(platform)
            .first()
            .copied()
            .unwrap_or_default()
    }
}

pub fn read_selected_cores(root: &Path) -> HashMap<String, Core> {
    crate::ini::read(root, SELECTED_CORE_FILE)
        .into_iter()
        .filter_map(|(stem, name)| Core::parse(&name).map(|core| (stem, core)))
        .collect()
}

pub fn core_for(root: &Path, stem: &str) -> Core {
    crate::ini::value(root, SELECTED_CORE_FILE, stem)
        .as_deref()
        .and_then(Core::parse)
        .unwrap_or_default()
}

/// The core `stem` of `platform` is played on: the one its system is set to play on (the open
/// cart's board), else the system's own default. A core is picked for a whole system; a game's
/// own, which X once picked, is no longer asked.
pub fn core_for_platform(root: &Path, _stem: &str, platform: Platform) -> Core {
    system_core(root, platform)
}

/// The key a system's own core is kept under among the games', which no file's name can be.
fn system_key(platform: Platform) -> String {
    format!("system/{}", platform.dir_name())
}

/// The core every game of `platform` is played on.
pub fn system_core(root: &Path, platform: Platform) -> Core {
    crate::ini::value(root, SELECTED_CORE_FILE, &system_key(platform))
        .as_deref()
        .and_then(Core::parse)
        .filter(|core| core.runs(platform))
        .unwrap_or_else(|| Core::default_for(platform))
}

pub fn write_system_core(root: &Path, platform: Platform, core: Core) -> std::io::Result<()> {
    crate::ini::write(root, SELECTED_CORE_FILE, &system_key(platform), core.as_str())
}

pub fn write_selected_core(root: &Path, stem: &str, core: Core) -> std::io::Result<()> {
    crate::ini::write(root, SELECTED_CORE_FILE, stem, core.as_str())
}
