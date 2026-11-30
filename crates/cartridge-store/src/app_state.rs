use std::path::{Path, PathBuf};

use crate::atomic::atomic_write;
use crate::backdrop::{colour_index, BackdropStyle, BACKDROP_COLOURS, NIGHT};
use crate::font::Font;
use crate::gb_palette::GbColors;
use crate::platform::Platform;
use crate::stick_lights::{light_colour_index, StickLights, LIGHT_COLOURS, LIGHT_LEVEL_MAX};

pub const BRIGHTNESS_MAX: u8 = 20;

/// The top of the 0 to 9 scale brightness was kept on before it had twenty steps.
const OLD_BRIGHTNESS_MAX: u8 = 9;
pub const BLUE_LIGHT_MAX: u8 = 9;
pub const VOLUME_MAX: u8 = 100;

pub const UTC_OFFSET_MIN: i16 = -720;
pub const UTC_OFFSET_MAX: i16 = 840;

pub const FF_SPEEDS: [u8; 4] = [2, 3, 4, 6];

pub const FF_SPEED_DEFAULT: u8 = 6;

/// How many bands the equalizer has.
pub const EQ_BANDS: usize = 11;

/// How far a band of the equalizer goes up or down, in dB.
pub const EQ_DB_MAX: i8 = 12;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AppState {
    pub cart: Option<String>,
    pub cart_platform: Option<Platform>,
    /// The cart the shelf last rested on, its platform and its place on that shelf: where the shelf
    /// opens when no game is to resume. The place is only a fallback, for a card that changed.
    /// Minutes without a press after which the handheld goes to sleep, 0 for never.
    /// RetroAchievements is on: games are followed for unlocks once an account is signed in.
    pub cheevos: bool,
    pub sleep_idle_min: u8,
    /// Minutes asleep after which it powers off, 0 for never: for the lid closed, a press of POWER
    /// and the idle sleep alike.
    pub sleep_off_min: u8,
    pub browsed: Option<String>,
    pub browsed_platform: Option<Platform>,
    pub browsed_index: usize,
    pub brightness: u8,
    pub blue_light: u8,
    pub volume: u8,
    pub volume_hp: u8,
    /// The level of whatever is plugged in or paired: a USB sound card, Bluetooth headphones, an
    /// HDMI monitor. Kept apart from the speaker's and the headphone jack's, whose gear is not
    /// theirs to be as loud as.
    pub volume_ext: u8,
    pub muted: bool,
    pub muted_hp: bool,
    pub muted_ext: bool,
    pub clock_set: bool,
    pub utc_offset_min: i16,
    pub rumble: bool,
    /// How hard the motor buzzes while rumble is on: 1 low, 2 medium, 3 high.
    pub rumble_level: u8,
    pub ff_speed: u8,
    pub ff_sound: bool,
    pub colour_correction: bool,
    /// The handhelds' cores blend each frame with the last, as the LCD the games were drawn
    /// for blurred them: flicker drawn as transparency shows as it did.
    pub lcd_ghosting: bool,
    /// The TV systems' games shown each frame blended with the last, as a TV's phosphor
    /// lingered. Off unless asked for, with SELECT+B in one of their games.
    pub tv_ghosting: bool,
    /// The colours a Game Boy only game is drawn in: Auto, the Game Boy Color's own colouring of
    /// it, or one of mGBA's named palettes.
    pub gb_palette: GbColors,
    /// The panel runs at 120 Hz where it can. On by default; written off when the panel
    /// refused it or lost it, and a card can set it off by hand to keep the panel at 60 Hz.
    pub high_refresh: bool,
    /// Home Wi-Fi is switched on.
    pub wifi: bool,
    /// SSH is switched on: BaseOS's dev images start its server at boot, and it is left
    /// running unless this is off.
    pub ssh: bool,
    /// Bluetooth is switched on: cartridge brings the radio up at boot, which BaseOS leaves
    /// blocked.
    pub bluetooth: bool,
    /// The shelf's background, once one was picked. Until then a card with a wallpaper shows
    /// it, and any other the default pattern.
    pub backdrop: Option<BackdropStyle>,
    /// The equalizer's bands, in dB, for the speaker and for headphones.
    pub eq: [i8; EQ_BANDS],
    pub eq_hp: [i8; EQ_BANDS],
    /// The pattern drifts.
    pub backdrop_moving: bool,
    /// Which of [`BACKDROP_COLOURS`] the pattern is in.
    pub backdrop_colour: u8,
    /// The font the bar's actions write their big words in.
    pub font: Font,
    /// How the analog sticks' lights glow.
    pub stick_lights: StickLights,
    /// Which of [`LIGHT_COLOURS`] the lights are in, in their own colour.
    pub light_colour: u8,
    /// How bright they are then, 1 to [`LIGHT_LEVEL_MAX`].
    pub light_level: u8,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            cart: None,
            cart_platform: None,
            cheevos: true,
            sleep_idle_min: 10,
            sleep_off_min: 3,
            browsed: None,
            browsed_platform: None,
            browsed_index: 0,
            brightness: 14,
            blue_light: 0,
            volume: 60,
            volume_hp: 60,
            volume_ext: 70,
            muted: false,
            muted_hp: false,
            muted_ext: false,
            clock_set: false,
            utc_offset_min: 0,
            rumble: true,
            rumble_level: RUMBLE_LEVEL_MAX,
            ff_speed: FF_SPEED_DEFAULT,
            ff_sound: false,
            colour_correction: false,
            lcd_ghosting: true,
            gb_palette: GbColors::Auto,
            high_refresh: true,
            wifi: false,
            ssh: true,
            bluetooth: false,
            backdrop: None,
            backdrop_moving: true,
            backdrop_colour: NIGHT,
            font: Font::Bold,
            stick_lights: StickLights::Off,
            light_colour: 6,
            light_level: 5,
            eq: [0; EQ_BANDS],
            eq_hp: [0; EQ_BANDS],
            tv_ghosting: false,
        }
    }
}

fn state_path(root: &Path) -> PathBuf {
    root.join("Config").join("cartridge.state")
}

pub fn read_app_state(root: &Path) -> AppState {
    read_app_state_for(root, None)
}

/// The state on the card, or for a card with none the one the handheld `target` (its BaseOS
/// model) starts at.
pub fn read_app_state_for(root: &Path, target: Option<&str>) -> AppState {
    std::fs::read(state_path(root))
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|s| parse(&s))
        .unwrap_or_else(|| AppState::for_target(target))
}

impl AppState {
    /// What a card starts at on the handheld `target`: the GKD 350H Ultra's amplifier is much
    /// stronger than the H700 handhelds', so it starts quieter.
    pub fn for_target(target: Option<&str>) -> AppState {
        let mut s = AppState::default();
        if target.is_some_and(|t| t.to_ascii_lowercase().starts_with("gkd")) {
            s.volume = 35;
            s.volume_hp = 30;
        }
        s
    }
}

/// The minutes of quiet the handheld may be left for before it sleeps, 0 for never.
pub const SLEEP_IDLE_CHOICES: [u8; 7] = [0, 1, 2, 5, 10, 15, 30];

/// The minutes it may sleep before it powers itself off, 0 for never.
pub const SLEEP_OFF_CHOICES: [u8; 7] = [0, 1, 3, 5, 10, 30, 60];

/// The strongest rumble level, the motor full on.
pub const RUMBLE_LEVEL_MAX: u8 = 3;

pub fn write_app_state(root: &Path, s: &AppState) -> std::io::Result<()> {
    let text = format!(
        "cart={}\ncart_platform={}\nbacklight={}\nblue_light={}\nvolume={}\nvolume_hp={}\nmuted={}\nmuted_hp={}\nclock_set={}\nutc_offset_min={}\nrumble={}\nrumble_level={}\nff_speed={}\nff_sound={}\ncolour_correction={}\nlcd_ghosting={}\ngb_palette={}\nhigh_refresh={}\nwifi={}\nssh={}\nbluetooth={}\nbackdrop={}\nbackdrop_moving={}\nbackdrop_colour={}\nfont={}\nstick_lights={}\nlight_colour={}\nlight_level={}\neq={}\neq_hp={}\ntv_ghosting={}\ncheevos={}\nsleep_idle_min={}\nsleep_off_min={}\nbrowsed={}\nbrowsed_platform={}\nbrowsed_index={}\nvolume_ext={}\nmuted_ext={}\n",
        s.cart.as_deref().unwrap_or(""),
        s.cart_platform.map_or(String::new(), platform_key),
        s.brightness,
        s.blue_light,
        s.volume,
        s.volume_hp,
        s.muted as u8,
        s.muted_hp as u8,
        s.clock_set as u8,
        s.utc_offset_min,
        s.rumble as u8,
        s.rumble_level,
        s.ff_speed,
        s.ff_sound as u8,
        s.colour_correction as u8,
        s.lcd_ghosting as u8,
        s.gb_palette.core_name(),
        s.high_refresh as u8,
        s.wifi as u8,
        if s.ssh { "on" } else { "off" },
        if s.bluetooth { "on" } else { "off" },
        s.backdrop.map_or("", BackdropStyle::key),
        s.backdrop_moving as u8,
        BACKDROP_COLOURS[(s.backdrop_colour as usize).min(BACKDROP_COLOURS.len() - 1)],
        s.font.key(),
        s.stick_lights.key(),
        LIGHT_COLOURS[(s.light_colour as usize).min(LIGHT_COLOURS.len() - 1)].0,
        s.light_level.clamp(1, LIGHT_LEVEL_MAX),
        eq_text(&s.eq),
        eq_text(&s.eq_hp),
        s.tv_ghosting as u8,
        s.cheevos as u8,
        s.sleep_idle_min,
        s.sleep_off_min,
        s.browsed.as_deref().unwrap_or(""),
        s.browsed_platform.map_or(String::new(), platform_key),
        s.browsed_index,
        s.volume_ext,
        s.muted_ext as u8,
    );
    atomic_write(&state_path(root), text.as_bytes())
}

fn parse(text: &str) -> Option<AppState> {
    let mut cart = None;
    let mut cart_platform = None;
    let mut brightness = None;
    let mut old_brightness = None;
    let mut blue_light = None;
    let mut volume = None;
    let mut volume_hp = None;
    let mut volume_ext = None;
    let mut muted_ext = None;
    let mut muted = None;
    let mut muted_hp = None;
    let mut clock_set = None;
    let mut utc_offset_min = None;
    let mut rumble = None;
    let mut rumble_level = None;
    let mut ff_speed = None;
    let mut ff_sound = None;
    let mut colour_correction = None;
    let mut lcd_ghosting = None;
    let mut gb_palette = None;
    let mut high_refresh = None;
    let mut wifi = None;
    let mut ssh = None;
    let mut bluetooth = None;
    let mut backdrop = None;
    let mut backdrop_moving = None;
    let mut backdrop_colour = None;
    let mut font = None;
    let mut stick_lights = None;
    let mut light_colour = None;
    let mut light_level = None;
    let mut eq = None;
    let mut eq_hp = None;
    let mut tv_ghosting = None;
    let mut cheevos = None;
    let mut sleep_idle_min = None;
    let mut sleep_off_min = None;
    let mut browsed = None;
    let mut browsed_platform = None;
    let mut browsed_index = None;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "cart" => cart = Some(value.to_string()),
            "cart_platform" => cart_platform = platform_value(value),
            "backlight" => brightness = Some(level(value, BRIGHTNESS_MAX)?),
            // the old scale, carried over to the nearest of the new steps
            "brightness" => {
                let old = level(value, OLD_BRIGHTNESS_MAX)?;
                old_brightness = Some(((u16::from(old) * u16::from(BRIGHTNESS_MAX) + 4) / 9) as u8);
            }
            "blue_light" => blue_light = Some(level(value, BLUE_LIGHT_MAX)?),
            "volume" => volume = Some(level(value, VOLUME_MAX)?),
            "volume_hp" => volume_hp = Some(level(value, VOLUME_MAX)?),
            "volume_ext" => volume_ext = Some(level(value, VOLUME_MAX)?),
            "muted_ext" => muted_ext = Some(level(value, 1)? == 1),
            "muted" => muted = Some(level(value, 1)? == 1),
            "muted_hp" => muted_hp = Some(level(value, 1)? == 1),
            "clock_set" => clock_set = Some(level(value, 1)? == 1),
            "utc_offset_min" => utc_offset_min = Some(offset(value)?),
            "rumble" => rumble = flag(value),
            "rumble_level" => {
                rumble_level = level(value, RUMBLE_LEVEL_MAX).filter(|&l| l >= 1);
            }
            "ff_speed" => ff_speed = ff_speed_value(value),
            "ff_sound" => ff_sound = flag(value),
            "colour_correction" => colour_correction = flag(value),
            "lcd_ghosting" => lcd_ghosting = flag(value),
            "gb_palette" => gb_palette = GbColors::parse(value),
            // anything but a clear 1 keeps the panel at 60 Hz, the rate it has always run at
            "high_refresh" => high_refresh = Some(flag(value).unwrap_or(false)),
            "wifi" => wifi = flag(value),
            "ssh" => ssh = on_off(value),
            "bluetooth" => bluetooth = on_off(value),
            "backdrop" => backdrop = BackdropStyle::from_key(value),
            "backdrop_moving" => backdrop_moving = flag(value),
            "backdrop_colour" => backdrop_colour = colour_index(value),
            "font" => font = Font::from_key(value),
            "stick_lights" => stick_lights = StickLights::from_key(value),
            "light_colour" => light_colour = light_colour_index(value),
            "light_level" => {
                light_level = value
                    .parse::<u8>()
                    .ok()
                    .map(|v| v.clamp(1, LIGHT_LEVEL_MAX))
            }
            "eq" => eq = eq_value(value),
            "eq_hp" => eq_hp = eq_value(value),
            "tv_ghosting" => tv_ghosting = flag(value),
            "cheevos" => cheevos = flag(value),
            "sleep_idle_min" => sleep_idle_min = value.parse().ok(),
            "sleep_off_min" => sleep_off_min = value.parse().ok(),
            "browsed" => browsed = Some(value.to_string()),
            "browsed_platform" => browsed_platform = platform_value(value),
            "browsed_index" => browsed_index = value.parse().ok(),
            _ => {}
        }
    }
    let cart = cart?;
    let fallback = AppState::default();
    Some(AppState {
        cart: (!cart.is_empty()).then_some(cart),
        cart_platform,
        cheevos: cheevos.unwrap_or(fallback.cheevos),
        sleep_idle_min: sleep_idle_min.unwrap_or(fallback.sleep_idle_min),
        sleep_off_min: sleep_off_min.unwrap_or(fallback.sleep_off_min),
        browsed: browsed.filter(|b| !b.is_empty()),
        browsed_platform,
        browsed_index: browsed_index.unwrap_or(0),
        brightness: brightness.or(old_brightness)?,
        blue_light: blue_light?,
        volume: volume?,
        volume_hp: volume_hp.or(volume)?,
        volume_ext: volume_ext.unwrap_or(fallback.volume_ext),
        muted_ext: muted_ext.unwrap_or(fallback.muted_ext),
        muted: muted?,
        muted_hp: muted_hp.or(muted)?,
        clock_set: clock_set?,
        utc_offset_min: utc_offset_min?,
        rumble: rumble.unwrap_or(fallback.rumble),
        rumble_level: rumble_level.unwrap_or(fallback.rumble_level),
        ff_speed: ff_speed.unwrap_or(fallback.ff_speed),
        ff_sound: ff_sound.unwrap_or(fallback.ff_sound),
        colour_correction: colour_correction.unwrap_or(fallback.colour_correction),
        lcd_ghosting: lcd_ghosting.unwrap_or(fallback.lcd_ghosting),
        gb_palette: gb_palette.unwrap_or(fallback.gb_palette),
        high_refresh: high_refresh.unwrap_or(fallback.high_refresh),
        wifi: wifi.unwrap_or(fallback.wifi),
        ssh: ssh.unwrap_or(fallback.ssh),
        bluetooth: bluetooth.unwrap_or(fallback.bluetooth),
        backdrop,
        backdrop_moving: backdrop_moving.unwrap_or(fallback.backdrop_moving),
        backdrop_colour: backdrop_colour.unwrap_or(fallback.backdrop_colour),
        font: font.unwrap_or(fallback.font),
        stick_lights: stick_lights.unwrap_or(fallback.stick_lights),
        light_colour: light_colour.unwrap_or(fallback.light_colour),
        light_level: light_level.unwrap_or(fallback.light_level),
        eq: eq.unwrap_or(fallback.eq),
        eq_hp: eq_hp.unwrap_or(fallback.eq_hp),
        tv_ghosting: tv_ghosting.unwrap_or(fallback.tv_ghosting),
    })
}

fn eq_text(bands: &[i8; EQ_BANDS]) -> String {
    bands.map(|b| b.to_string()).join(",")
}

/// The bands' middles, in Hz, low to high: an octave apart from 31 Hz, and 12 kHz between the
/// last two, where the treble's air sits.
pub const EQ_HZ: [f32; EQ_BANDS] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 12000.0, 16000.0,
];

/// The five bands cartridge had before (150 Hz to 6 kHz), which a card's state may still hold.
const EQ_HZ_FIVE: [f32; 5] = [150.0, 400.0, 1000.0, 2500.0, 6000.0];

/// Eleven bands in dB, each within the equalizer's reach, or the five of before carried onto
/// the eleven along the curve they drew; anything else reads as flat.
fn eq_value(value: &str) -> Option<[i8; EQ_BANDS]> {
    let bands: Vec<i8> = value
        .split(',')
        .map(|b| b.trim().parse().ok().filter(|b: &i8| b.abs() <= EQ_DB_MAX))
        .collect::<Option<_>>()?;
    match bands.len() {
        EQ_BANDS => bands.try_into().ok(),
        5 => Some(eq_from_five(&bands)),
        _ => None,
    }
}

/// Five bands' gains as the eleven's: each band at the five's curve where it lies, straight
/// between their middles on a scale of octaves, held at the ends past them.
pub fn eq_from_five(five: &[i8]) -> [i8; EQ_BANDS] {
    EQ_HZ.map(|hz| {
        let x = hz.log2();
        let at = EQ_HZ_FIVE.iter().position(|f| f.log2() >= x);
        let db = match at {
            Some(0) => f32::from(five[0]),
            None => f32::from(five[4]),
            Some(i) => {
                let (x0, x1) = (EQ_HZ_FIVE[i - 1].log2(), EQ_HZ_FIVE[i].log2());
                let t = (x - x0) / (x1 - x0);
                f32::from(five[i - 1]) + t * f32::from(five[i] - five[i - 1])
            }
        };
        db.round() as i8
    })
}

fn platform_key(platform: Platform) -> String {
    platform.dir_name().to_ascii_lowercase()
}

fn platform_value(value: &str) -> Option<Platform> {
    Platform::ALL
        .into_iter()
        .find(|p| value.eq_ignore_ascii_case(p.dir_name()))
}

fn offset(value: &str) -> Option<i16> {
    value
        .parse()
        .ok()
        .filter(|n| (UTC_OFFSET_MIN..=UTC_OFFSET_MAX).contains(n))
}

fn ff_speed_value(value: &str) -> Option<u8> {
    value.parse().ok().filter(|n| FF_SPEEDS.contains(n))
}

fn level(value: &str, max: u8) -> Option<u8> {
    value.parse().ok().filter(|n| *n <= max)
}

fn flag(value: &str) -> Option<bool> {
    level(value, 1).map(|n| n == 1)
}

/// A setting written as a word, `on` or `off`.
fn on_off(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}
