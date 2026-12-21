use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cartridge_gfx::{out_h, out_w};
use cartridge_input::{Action, Btn, Keys, MUTE_CHORD_MS};
use cartridge_power::{Battery, Charge, LedState, LidPolicy, Power, RepairResult};
use cartridge_retro::LinkChannel;
use cartridge_store::{
    format_stamp, scan, write_app_state, AppState, BackdropStyle, Cart, Core, GbColors, GbPalette,
    Platform, StateEntry, StateRing, Theme, BLUE_LIGHT_MAX, BRIGHTNESS_MAX, VOLUME_MAX,
};
use cartridge_ui::kit::action::Font;
use cartridge_ui::kit::fade::stepped;
use cartridge_ui::{
    backdrop_shift, board_from, board_zoom, draw_backdrop, draw_pattern, draw_solid, ease, grown,
    lid_of, lift_of, model_box, model_cart_at, on_board, posed_cart, posed_face, push_cart_side,
    sockets_of, CartDive, CartMeshes, CartModel, ChromeColours, ClockPicker, CornerBadge, Draw,
    FfState, GaugeIcon, GbShell, Hud, HudKind, KeyboardFaces, LinkBadge, LinkFaces, Links, Millis,
    Placed, Polaroids, PowerChoice, Refusal, SettingsFaces, SettingsRow, Shelf, Sockets, TexId,
    Toast, GBA_SOCKETS, HOP_LIFT, LID_SHADOW_H, LID_SHADOW_W, SHADOW_AT, SHADOW_H, SPRITE_PX,
    TOP_BAR_H, TURN_PAD,
};

use crate::audio::Sfx;
use crate::background_screen::{Backdrop, BackgroundScreen};
use crate::bluetooth::bluetooth_jobs;
use crate::bluetooth_screen::{Bluetooth, BluetoothScreen};
use crate::boot_fade::BootFade;
use crate::cheevos_screen::CheevosScreen;
use crate::core_picker::{Chip, CorePicker, Outcome, Press};
use crate::disc_screen::{DiscBar, DiscScreen};
use crate::equalizer_screen::EqualizerScreen;
use crate::label_screen::{Labels, LabelsScreen};
use crate::label_sync::{label_jobs, Account, LabelJobs, NoKey, Want};
use crate::link_kind::{link_carried, link_kind, serial_option, LinkKind};
use crate::link_radio::{radio_jobs, LinkRole, RadioJob, RadioJobs};
use crate::link_screen::{LinkBar, LinkSprites};
use crate::link_start::{link_port, LinkFail, LinkProgress, LinkStarter, LinkStep};
use crate::nav::{even, offsets, Dir, End, Offsets, Slide, SLIDE_MS};
use crate::opening::Opening;
use crate::persist::{self, Snapshot};
use crate::screens::bar::BarFaces;
use crate::screens::clock::clock_screen;
use crate::screens::info::InfoScreen;
use crate::screens::keyboard::typing_of;
use crate::screens::lone::Lone;
use crate::screens::power::{PowerScreen, PowerSlide};
use crate::sleep_screen::SleepScreen;
use crate::ssh::{ssh_server, Ssh};
use crate::start_notice::StartNotice;
use crate::video_mode::{self, VideoMode};
use crate::wifi::{wifi_jobs, WifiJobs};
use crate::wifi_screen::{Summary, Watch, Wifi, WifiScreen};

pub const INSERT_S: f32 = 0.88;
const INSERT_HOLD_S: f32 = 0.28;

pub const SEATED_AT: f32 = INSERT_S - INSERT_HOLD_S;

pub const EJECT_S: f32 = SEATED_AT;

/// How long the launcher's buzzes run: a tick as the shelf moves on, a thump as a cart seats,
/// comes out, or the handheld powers off.
pub const SHELF_BUZZ_MS: Millis = 40;
pub const THUMP_MS: Millis = 250;
/// The short buzz as an achievement is earned.
pub const UNLOCK_BUZZ_MS: Millis = 120;

const EJECT_HOLD_S: f32 = 0.2;

const POWER_ON_S: f32 = 0.6;

const POWER_OFF_S: f32 = 0.5;

const VOLUME_STEP: u8 = 5;

/// What the level of something plugged in is multiplied by for the sound (see `playback_volume`).
const EXTERNAL_BOOST: f32 = 1.6;

const AUTOSAVE_MS: Millis = 60_000;

/// How long the shelf rests on a cart before that is written down.
const BROWSE_SAVE_MS: Millis = 2_000;

/// How often the autosave takes the resume state too, not just the save RAM: a state runs to
/// megabytes (a PlayStation game's five, a DS game's more) and changes every minute of play, so
/// writing it at each autosave wears the card for little; ejecting, sleeping and powering off
/// still write it at once.
const STATE_AUTOSAVE_MS: Millis = 300_000;

const BATTERY_CRITICAL: u8 = 5;

/// The least charge a card repair starts on unplugged: a repair cut off by a flat battery could
/// leave the card worse.
const REPAIR_BATTERY_MIN: u8 = 20;

const BATTERY_POLL_MS: Millis = 10_000;

const CHARGE_POLL_MS: Millis = 1_000;
const HEADPHONES_POLL_MS: Millis = 500;

const BATTERY_LOW: u8 = 20;

pub const LINK_LOST_MS: Millis = 2000;

const PLAY_HOLD_MS: Millis = 500;

/// How long the screen after the power menu's choice is drawn before cartridge may restart or
/// power off: its slide in, and a few frames at rest, so the frame left on the panel while the
/// platform takes the handheld down is the still one.
const SHUTDOWN_SHOW_MS: Millis = SLIDE_MS + 120;

/// How long the shelf's pill takes to rise into place with a new system or letter.
const PILL_IN_MS: Millis = 220;
/// How long a letter jumped to stays in the pill before the system comes back.
const LETTER_SHOWN_MS: Millis = 2200;
/// The core picker's lid, the cart's own face, turned `turn` as it lifts and spun `yaw` as it
/// leaves the shelf. Unspun, it is drawn exactly as it was before carts swayed.
fn push_lid(out: &mut Vec<Draw>, at: (f32, f32, f32, f32), tex: TexId, turn: f32, yaw: f32) {
    let (x, y, w, h) = at;
    push_cart_side(out, at, tex, turn, yaw, 1.0, 1.0);
    out.push(match yaw == 0.0 {
        true => Draw::Turned {
            x,
            y,
            w,
            h,
            tex,
            alpha: 1.0,
            turn,
        },
        false => posed_face(at, tex, 1.0, turn, yaw),
    });
}

/// How far under the resting lid's bottom edge the middle of its shadow falls.
const LID_SHADOW_DROP: f32 = 29.0;
const FACES_WAIT_MS: Millis = 1500;
/// How far under the open board its system's settings stand, in art pixels.
const CARD_GAP: f32 = 2.0;

const ALERT_HOLD: f32 = 0.45;
const ALERT_GONE: f32 = 0.9;

const CLOCK_FLOOR: i64 = 1_577_836_800;

struct LinkSession {
    client_id: u16,
    lost_at: Option<Millis>,
}

struct LinkStarting {
    starter: LinkStarter,
    client_id: u16,
}

struct Reload {
    stem: String,
    role: LinkRow,
    cancelled: bool,
    from: LinkKind,
    from_serial: &'static str,
    fallback: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GameMenu {
    Pick(LinkRow),
    Working {
        role: LinkRow,
        step: LinkStep,
        since: Millis,
    },
    Linked {
        role: LinkRow,
        worked: Millis,
        since: Millis,
        opened: bool,
    },
    Failed {
        role: LinkRow,
        fail: LinkFail,
        worked: Millis,
        since: Millis,
    },
    Unplug {
        role: LinkRow,
        since: Millis,
    },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LinkRow {
    Host,
    Join,
}

impl LinkRow {
    pub const ALL: [LinkRow; 2] = [LinkRow::Host, LinkRow::Join];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn text(self) -> &'static str {
        match self {
            LinkRow::Host => "Host",
            LinkRow::Join => "Join",
        }
    }

    pub fn role(self) -> LinkRole {
        match self {
            LinkRow::Host => LinkRole::Host,
            LinkRow::Join => LinkRole::Join,
        }
    }

    pub fn client_id(self) -> u16 {
        match self {
            LinkRow::Host => 0,
            LinkRow::Join => 1,
        }
    }

    pub fn other(self) -> LinkRow {
        match self {
            LinkRow::Host => LinkRow::Join,
            LinkRow::Join => LinkRow::Host,
        }
    }

    pub fn from_client_id(id: u16) -> LinkRow {
        if id == 0 {
            LinkRow::Host
        } else {
            LinkRow::Join
        }
    }
}

pub const LINKED_HOLD_MS: Millis = 1000;

pub const UNPLUG_HOLD_MS: Millis = 420;

#[derive(Clone, Debug)]
pub enum Phase {
    SetClock {
        picker: ClockPicker,
        seed: i64,
        from_menu: bool,
    },
    Shelf,
    /// The settings START opens on the shelf, with `row` lit.
    Settings {
        row: SettingsRow,
    },
    /// What the buttons do, on the shelf and in a game, opened with a SELECT tap on the shelf.
    Inserting {
        cart: String,
        t: f32,
        core_ready: bool,
        resumed: bool,
        clean: bool,
    },
    Playing {
        cart: String,
    },
    Ejecting {
        cart: String,
        t: f32,
    },
    Polaroids {
        cart: String,
    },
    About,
    Network(WifiScreen),
    /// Bluetooth and its devices, opened from Settings.
    Bluetooth(BluetoothScreen),
    /// The panel Y opened on one of Network's rows: Wi-Fi, network time or SSH.
    Info(InfoScreen),
    Labels(LabelsScreen),
    /// RetroAchievements, opened from Settings.
    Cheevos(CheevosScreen),
    Background(BackgroundScreen),
    /// The equalizer, opened from Settings.
    Equalizer(EqualizerScreen),
    /// When the handheld sleeps and powers off by itself, opened from Settings.
    Sleep(SleepScreen),
    /// SELECT on a shelf: its system's settings.
    System(crate::system_config::SystemScreen),
    /// The music player, opened by A on a tape of songs.
    Music(crate::screens::music_play::MusicScreen),
    /// The video player, opened by A on a VHS tape.
    Video(crate::screens::video_play::VideoScreen),
    /// The picture viewer, opened by A on a Polaroid.
    Pictures(crate::screens::picture_view::ViewScreen),
    /// The book reader, opened by A on a book.
    Reader,
    /// An app the frontend draws itself, opened by A on its diskette.
    App(crate::screens::apps::AppScreen),
    Doze {
        cart: Option<String>,
    },
}

/// What the bar across the top prints beside its icons: the time, the battery's figure, and the
/// bolt shown while the handheld charges, baked in its ink. The save-state switcher shows the
/// same bar.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Readouts {
    pub clock: cartridge_ui::Printed,
    pub percent: cartridge_ui::Printed,
    pub bolt: Option<TexId>,
}

pub struct App {
    pub(crate) phase: Phase,
    pub(crate) shelves: Vec<(Platform, Shelf)>,
    /// Every cart scanned, whatever the shelves show: Five Games shows only a few of them.
    pub(crate) all_carts: Vec<Cart>,
    /// The games Five Games keeps the handheld to, while it is on.
    pub(crate) focus: Option<Vec<(Platform, String)>>,
    /// The games marked so far while Five Games' games are being picked on the shelf.
    pub(crate) picking: Option<Vec<(Platform, String)>>,
    /// The shelves were laid out again, so every face has to be drawn again.
    pub(crate) faces_stale: bool,
    /// The faces of the shelves laid out anew, for their textures to be given back.
    pub(crate) dropped_faces: Vec<TexId>,
    pub(crate) shelf_at: usize,
    pub(crate) play_held: Option<Millis>,
    pub(crate) refusal: Option<Refusal>,
    pub(crate) refused_from: Option<f32>,
    pub(crate) alert_face: Option<TexId>,
    /// What holding POWER has put over the screen: its menu, or the screen after its choice.
    pub(crate) power_screen: Option<PowerScreen>,
    /// The slide to or from a power screen under way.
    pub(crate) power_slide: Option<PowerSlide>,
    /// The POWER menu's panel, and the one shown after its choice, once baked.
    pub(crate) power_menu_panel: Option<Lone>,
    pub(crate) going_panel: Option<Lone>,
    pub(crate) core_picker: Option<CorePicker>,
    /// The performance overlay's counters while it is shown (SELECT+START), and its box.
    pub(crate) perf: Option<crate::perf_overlay::PerfMeter>,
    pub(crate) perf_panel: Option<Lone>,
    /// The frames the frontend has drawn, for the overlay outside a game.
    pub(crate) ui_frames: u64,
    /// The open cart's settings under its board, while the picker is open.
    pub(crate) card: Option<crate::system_config::Card>,
    pub(crate) card_panel: Option<Lone>,
    pub(crate) core_board_face: Option<TexId>,
    pub(crate) core_lid_face: Option<TexId>,
    pub(crate) core_faces_stem: Option<String>,
    pub(crate) core_socket_faces: Vec<TexId>,
    pub(crate) core_chip_faces: Vec<TexId>,
    pub(crate) core_blank_chip_face: Option<TexId>,
    pub(crate) core_chip_shadow_face: Option<TexId>,
    /// The blank chip and its shadow for each board whose sockets are not the GBA's.
    pub(crate) core_chip_faces_for: Vec<(Sockets, TexId, TexId)>,
    pub(crate) core_lid_shadow_face: Option<TexId>,
    pub(crate) game_menu: Option<GameMenu>,
    /// The DISC screen SELECT + MENU opens over a PlayStation game on several discs.
    pub(crate) disc_screen: Option<DiscScreen>,
    /// The core's own options, SELECT + MENU opens over a game where there is no other screen
    /// there, its panel, and an option changed on it for the core.
    pub(crate) core_options: Option<crate::core_options::CoreOptionsScreen>,
    pub(crate) core_options_panel: Option<Lone>,
    pub(crate) core_option_pending: Option<(String, String)>,
    /// The cart's colour, Y opens on the shelf, and its panel.
    pub(crate) shell_screen: Option<crate::shell_screen::ShellScreen>,
    pub(crate) shell_panel: Option<Lone>,
    /// The game a disc was swapped into the drive of, and that disc, counting from 0.
    pub(crate) disc_in: Option<(String, usize)>,
    /// A disc swapped in that the core has yet to be handed.
    pub(crate) disc_swap: Option<usize>,
    /// The DISC screen's panel, and its bar.
    pub(crate) disc_panel: Option<Lone>,
    pub(crate) disc_bar: Option<DiscBar>,
    /// The guide a short MENU press opens over a game, its page as uploaded, where the player
    /// was in each guide, and the guide read last for each game.
    pub(crate) guide: Option<crate::guide_screen::GuideScreen>,
    pub(crate) guide_tex: Option<TexId>,
    pub(crate) guide_marks: Option<crate::guide_screen::GuideMarks>,
    pub(crate) guide_last: HashMap<String, String>,
    pub(crate) link_sprites: Option<LinkSprites>,
    pub(crate) link_hardware: LinkKind,
    pub(crate) last_role: LinkRow,
    pub(crate) link_choices: HashMap<String, LinkKind>,
    pub(crate) link_loaded: Option<&'static str>,
    pub(crate) link_reload: Option<(String, &'static str)>,
    reload: Option<Reload>,
    /// The link screen's LINK panel, and its bar.
    pub(crate) link_panel: Option<Lone>,
    pub(crate) link_bar: Option<LinkBar>,
    starting: Option<LinkStarting>,
    pub(crate) link_transport: Option<(u16, Box<dyn LinkChannel>)>,
    pub(crate) restarting: bool,
    pub(crate) act_at: Millis,
    pub(crate) root: Option<PathBuf>,
    pub(crate) tracker: crate::tracker::Tracker,
    pub(crate) state: AppState,
    pub(crate) vol_before: Vec<(u8, bool, Millis)>,
    pub(crate) snapshot: Option<Box<dyn Snapshot>>,
    pub(crate) core: Core,
    pub(crate) colour_pending: Option<bool>,
    /// The LCD's ghosting as last changed, for the running core, until the session takes it.
    pub(crate) ghosting_pending: Option<bool>,
    /// The game was opened in a named palette, so another can be set on the running core.
    palette_live: bool,
    /// The palette as last stepped, for the running core, until the session takes it.
    palette_pending: Option<GbPalette>,
    pub(crate) link_player: Option<u8>,
    pub(crate) platform: Platform,
    pub(crate) named_core: bool,
    pub(crate) video_mode: VideoMode,
    pub(crate) look: cartridge_gfx::Look,
    link: Option<LinkSession>,
    pub(crate) sfx: Option<Sfx>,
    /// A buzz the launcher asks of the motor, in milliseconds: a tick as the shelf moves, a
    /// thump as a cart seats.
    buzz: Option<Millis>,
    /// The shelf and the cart on it last frame, to tick when they change.
    spot: (usize, usize),
    pub(crate) polaroids: Option<Polaroids>,
    pub(crate) clock_panel: Option<Lone>,
    pub(crate) settings_faces: Option<SettingsFaces>,
    pub(crate) about_modal: Option<Lone>,
    pub(crate) app_modal: Option<Lone>,
    /// A program of its own an app's diskette asked for (the file manager), and what it runs.
    pub(crate) hand_over_to: Option<(&'static str, PathBuf)>,
    pub(crate) wallpaper: Option<TexId>,
    /// The top bar's clock, figure and bolt, baked in its ink.
    pub(crate) top_readouts: Readouts,
    pub(crate) shelf_platform: cartridge_ui::Printed,
    /// The selected game's name, printed under the row.
    pub(crate) shelf_title: cartridge_ui::Printed,
    pub(crate) name_pending: bool,
    /// A game's start took cartridge down last time: the boot leaves it on the shelf, or the
    /// seated cart where that game is not there, rather than resume either.
    hold_resume: bool,
    /// The letter jumped to with Up or Down, shown in the pill for a while in place of the
    /// system.
    pub(crate) pill_letter: Option<char>,
    /// When the pill rose with what it shows now.
    pub(crate) shelf_named: Option<Millis>,
    pub(crate) hud: Hud,
    pub(crate) screen: f32,
    pub(crate) game_ready: bool,
    pub(crate) clock: f64,
    pub(crate) power: Option<Power>,
    pub(crate) dozed_at: Millis,
    /// When something was last pressed, for the sleep after the quiet.
    pub(crate) last_input_at: Millis,
    /// The handheld went to sleep by itself, its lid open: any button wakes it.
    dozed_idle: bool,
    /// The lid is closed.
    lid_closed: bool,
    pub(crate) woke_on_press: bool,
    /// POWER tapped while music plays: the screen dark and every key but the volume and POWER
    /// let be, the music playing on.
    pub(crate) screen_off: bool,
    /// Last shoulder button tap and when it happened while `screen_off`, for double-tap skipping.
    screen_off_skip_tap: Option<(Btn, Millis)>,
    /// When the shelf's resting place, changed, is written to the state file: a little after the
    /// last move, so scrolling is not a write for every cart passed.
    browse_save_at: Option<Millis>,
    pub(crate) autosave_at: Millis,
    /// When the autosave next takes the resume state as well as the save RAM.
    pub(crate) state_autosave_at: Millis,
    pub(crate) pending_save: Option<std::thread::JoinHandle<()>>,
    pub(crate) battery_at: Millis,
    /// The folders open on the Music shelf, from `Music/` down, and the tape each was entered
    /// from.
    pub(crate) media_path: [Vec<String>; 4],
    pub(crate) media_back: [Vec<usize>; 4],
    /// The Music shelf holds other tapes than the faces it was last drawn with: only they are
    /// drawn again, not every game's.
    pub(crate) media_stale: Vec<Platform>,
    /// The song that plays, if any, and the ring it plays into.
    pub(crate) music: Option<crate::music_player::Player>,
    pub(crate) audio_ring: Option<std::sync::Arc<crate::audio::Ring>>,
    pub(crate) music_panel: Option<Lone>,
    /// The screen is dimmed and the stick lights are off, the player having stood unused.
    pub(crate) music_dim: bool,
    /// The line the tape that plays is kept under, and when its place was last written.
    pub(crate) music_key: Option<String>,
    pub(crate) media_saved_at: Millis,
    /// The video that plays, if any, the panel over it, and how its picture is laid on the screen.
    pub(crate) video: Option<crate::video_player::Player>,
    pub(crate) video_panel: Option<Lone>,
    /// The picture viewer's loader, the folder it shows and its panel.
    pub(crate) picture_loader: Option<crate::picture_loader::Loader>,
    /// The cover of the song the music player plays, decoded behind its panel.
    pub(crate) music_cover: Option<crate::picture_loader::Loader>,
    pub(crate) picture_folder: Option<std::path::PathBuf>,
    pub(crate) viewer_panel: Option<Lone>,
    /// The book that is open, and its page as uploaded.
    pub(crate) reader: Option<crate::screens::reader::ReaderScreen>,
    pub(crate) reader_tex: Option<TexId>,
    hotplug: crate::hdmi_watch::Hotplug,
    /// The card was found mounted read-only at the last look: nothing saves, and SELECT+START
    /// offers to repair it.
    card_read_only: bool,
    /// The card is being handed to the repair once the screen has said so.
    repairing: bool,
    pub(crate) charge_at: Millis,
    pub(crate) headphones: bool,
    /// What is plugged in or paired takes the sound (USB, Bluetooth, HDMI): it has a level of its
    /// own, as the speaker and the headphone jack have.
    pub(crate) external: bool,
    pub(crate) headphones_at: Millis,
    pub(crate) battery: Option<Battery>,
    pub(crate) last_led: Option<LedState>,
    pub(crate) powering_off: bool,
    pub(crate) radio: Box<dyn RadioJobs>,
    pub(crate) wifi: Wifi,
    pub(crate) ssh: Ssh,
    pub(crate) network_faces: Option<cartridge_ui::network::NetworkFaces>,
    pub(crate) info_faces: Option<cartridge_ui::network::InfoFaces>,
    pub(crate) keyboard_faces: Option<KeyboardFaces>,
    pub(crate) link_faces: Option<LinkFaces>,
    pub(crate) bluetooth: Bluetooth,
    /// The Bluetooth modal's faces, laid out as Network's.
    pub(crate) bluetooth_faces: Option<cartridge_ui::network::NetworkFaces>,
    pub(crate) labels: Labels,
    pub(crate) labels_panel: Option<Lone>,
    pub(crate) cheevos_panel: Option<Lone>,
    /// Carts whose labels arrived and whose faces are still drawn without them.
    pub(crate) stale_faces: Vec<(Platform, String)>,
    pub(crate) background_panel: Option<Lone>,
    pub(crate) equalizer_panel: Option<Lone>,
    pub(crate) sleep_panel: Option<Lone>,
    pub(crate) system_panel: Option<Lone>,
    /// How much the handheld spends on the game's system (the SYSTEM screen's Performance).
    pub(crate) performance: crate::system_config::Performance,
    /// The pattern the shelf is drawn over, the width of its picture, and what it was drawn
    /// as, so a stale one is not shown while the new one is made.
    pub(crate) backdrop_face: Option<(TexId, u32, BackdropStyle, u8)>,
    /// The move between screens under way, while it slides.
    pub(crate) slide: Option<Slide>,
    /// The card's Config/theme.txt, which the shelf's chrome is drawn in when there is one.
    pub(crate) theme: Option<Theme>,
    /// The bar along the bottom: its actions and the hints between them.
    pub(crate) bar_faces: Option<BarFaces>,
    /// The boot logo over the shelf while it fades out at boot.
    pub(crate) boot_fade: Option<BootFade>,
    /// The opening over the shelf while it plays at boot.
    pub(crate) opening: Option<Opening>,
    /// The notice that the last start of a game took cartridge down, from the boot that found
    /// it noted until it is put away.
    pub(crate) start_notice: Option<StartNotice>,
}

fn shelves_of(carts: Vec<Cart>) -> Vec<(Platform, Shelf)> {
    let mut rows: Vec<(Platform, Vec<Cart>)> =
        Platform::ALL.iter().map(|p| (*p, Vec::new())).collect();
    for cart in carts {
        if let Some((_, row)) = rows.iter_mut().find(|(p, _)| *p == cart.platform) {
            row.push(cart);
        }
    }
    rows.into_iter()
        .map(|(platform, carts)| (platform, playful(Shelf::new(carts))))
        .collect()
}

impl App {
    pub fn new(carts: Vec<Cart>) -> Self {
        let all_carts = carts.clone();
        let shelves = shelves_of(carts);
        let shelf_at = shelves
            .iter()
            .position(|(_, s)| !s.carts.is_empty())
            .unwrap_or(0);
        App {
            radio: radio_jobs(),
            wifi: Wifi::new(wifi_jobs()),
            ssh: Ssh::new(ssh_server()),
            network_faces: None,
            info_faces: None,
            all_carts,
            focus: None,
            picking: None,
            faces_stale: false,
            dropped_faces: Vec::new(),
            keyboard_faces: None,
            link_faces: None,
            bluetooth: Bluetooth::new(bluetooth_jobs()),
            bluetooth_faces: None,
            labels: Labels::new(Box::new(NoKey::default()), None),
            labels_panel: None,
            cheevos_panel: None,
            stale_faces: Vec::new(),
            background_panel: None,
            equalizer_panel: None,
            sleep_panel: None,
            system_panel: None,
            performance: Default::default(),
            backdrop_face: None,
            slide: None,
            theme: None,
            bar_faces: None,
            boot_fade: None,
            opening: None,
            start_notice: None,
            phase: Phase::Shelf,
            shelves,
            shelf_at,
            play_held: None,
            refusal: None,
            refused_from: None,
            alert_face: None,
            power_screen: None,
            power_slide: None,
            power_menu_panel: None,
            going_panel: None,
            core_picker: None,
            perf: None,
            perf_panel: None,
            ui_frames: 0,
            card: None,
            card_panel: None,
            core_board_face: None,
            core_lid_face: None,
            core_faces_stem: None,
            core_socket_faces: Vec::new(),
            core_chip_faces: Vec::new(),
            core_blank_chip_face: None,
            core_chip_shadow_face: None,
            core_chip_faces_for: Vec::new(),
            core_lid_shadow_face: None,
            game_menu: None,
            disc_screen: None,
            core_options: None,
            core_options_panel: None,
            core_option_pending: None,
            shell_screen: None,
            shell_panel: None,
            disc_in: None,
            disc_swap: None,
            disc_panel: None,
            disc_bar: None,
            guide: None,
            guide_tex: None,
            guide_marks: None,
            guide_last: HashMap::new(),
            link_sprites: None,
            link_hardware: LinkKind::Cable,
            last_role: LinkRow::Host,
            link_choices: HashMap::new(),
            link_loaded: None,
            link_reload: None,
            reload: None,
            link_panel: None,
            link_bar: None,
            starting: None,
            link_transport: None,
            restarting: false,
            act_at: 0,
            root: None,
            tracker: Default::default(),
            state: AppState::default(),
            vol_before: Vec::new(),
            snapshot: None,
            core: Core::default(),
            colour_pending: None,
            ghosting_pending: None,
            palette_live: false,
            palette_pending: None,
            link_player: None,
            platform: Platform::default(),
            named_core: false,
            video_mode: VideoMode::default(),
            look: cartridge_gfx::Look::Off,
            link: None,
            sfx: None,
            buzz: None,
            spot: (usize::MAX, usize::MAX),
            polaroids: None,
            clock_panel: None,
            settings_faces: None,
            about_modal: None,
            app_modal: None,
            hand_over_to: None,
            wallpaper: None,
            top_readouts: Readouts::default(),
            shelf_platform: cartridge_ui::Printed::default(),
            shelf_title: cartridge_ui::Printed::default(),
            name_pending: false,
            hold_resume: false,
            pill_letter: None,
            shelf_named: None,
            hud: Hud::new(),
            screen: 0.0,
            game_ready: false,
            clock: 0.0,
            power: None,
            dozed_at: 0,
            last_input_at: 0,
            dozed_idle: false,
            lid_closed: false,
            woke_on_press: false,
            screen_off: false,
            screen_off_skip_tap: None,
            browse_save_at: None,
            autosave_at: AUTOSAVE_MS,
            state_autosave_at: STATE_AUTOSAVE_MS,
            pending_save: None,
            battery_at: BATTERY_POLL_MS,
            media_path: Default::default(),
            media_back: Default::default(),
            media_stale: Vec::new(),
            music: None,
            audio_ring: None,
            music_panel: None,
            music_dim: false,
            music_key: None,
            media_saved_at: 0,
            video: None,
            video_panel: None,
            picture_loader: None,
            music_cover: None,
            picture_folder: None,
            viewer_panel: None,
            reader: None,
            reader_tex: None,
            hotplug: crate::hdmi_watch::Hotplug::default(),
            card_read_only: false,
            repairing: false,
            charge_at: CHARGE_POLL_MS,
            headphones: false,
            external: false,
            headphones_at: 0,
            battery: None,
            last_led: None,
            powering_off: false,
        }
    }

    pub fn boot(root: &Path) -> Self {
        crate::root::ensure(root);
        cartridge_ui::set_theme(Theme::read(root));
        let mut app = App::new(scan(root).unwrap_or_default());
        app.root = Some(root.to_path_buf());
        app.theme = Theme::read_override(root);
        let target = cartridge_power::baseos_release().and_then(|r| r.target);
        app.state = cartridge_store::read_app_state_for(root, target.as_deref());
        // fast forward is at its one speed, 6X, with no sound; a file that says otherwise is
        // from before the settings for them were taken out
        app.state.ff_speed = cartridge_store::FF_SPEED_DEFAULT;
        app.state.ff_sound = false;
        app.focus = cartridge_store::read_focus(root);
        if app.focus.is_some() {
            app.lay_out_shelves();
        }
        app.fill_all_media();
        app.wifi.start(app.state.wifi);
        app.ssh.start(app.state.ssh, Some(root));
        app.bluetooth.start(app.state.bluetooth);
        app.load_pads(root);
        app.glow_sticks();
        app.labels = Labels::new(label_jobs(root), Account::load(root));
        if let Some(fell) = persist::take_starting(root) {
            eprintln!("cartridge: {fell} took cartridge down as it started; it is not resumed");
            app.hold_resume = true;
            app.start_notice = StartNotice::of(root, &fell);
        }
        if app.state.clock_set {
            app.start();
        } else {
            app.phase = clock_screen(system_secs(), 0, false);
        }
        app
    }

    pub(crate) fn start(&mut self) {
        // the game whose start took cartridge down is the one left on the shelf; a notice
        // naming a game not on the shelf would be wrong to say it was left there
        let fell = self
            .start_notice_names()
            .and_then(|f| self.seat_of(&f.stem, Some(f.platform)));
        if fell.is_none() {
            self.start_notice = None;
        }
        let seated = if fell.is_some() {
            fell
        } else if self.single_cart() {
            Some((self.shelf_at, 0))
        } else {
            let stem = self.state.cart.clone();
            let platform = self.state.cart_platform;
            stem.and_then(|stem| self.seat_of(&stem, platform))
        };
        self.phase = Phase::Shelf;
        let held = std::mem::take(&mut self.hold_resume);
        match seated {
            Some((at, i)) if held => {
                self.shelf_at = at;
                self.shelf_mut().select(i);
                self.state.cart = None;
                self.state.cart_platform = None;
                self.name_pending = true;
            }
            Some((at, i)) => {
                self.shelf_at = at;
                self.shelf_mut().select(i);
                self.insert(false);
                if let Phase::Inserting { resumed, t, .. } = &mut self.phase {
                    *resumed = true;
                    *t = INSERT_S;
                }
            }
            None => {
                self.state.cart = None;
                self.state.cart_platform = None;
                self.name_pending = true;
                self.rest_where_left();
            }
        }
    }

    /// Puts the shelf where it was last browsed: on that cart if it is still on the card, else at
    /// the same place on that platform's shelf, kept within it, else where it opened. Whatever
    /// changed on the card while the handheld was off, it opens on something.
    fn rest_where_left(&mut self) {
        let platform = self.state.browsed_platform;
        let exact = self
            .state
            .browsed
            .clone()
            .and_then(|stem| self.seat_of(&stem, platform));
        let near = || {
            let at = self
                .shelves
                .iter()
                .position(|(p, s)| Some(*p) == platform && !s.carts.is_empty())?;
            let last = self.shelves[at].1.carts.len() - 1;
            Some((at, self.state.browsed_index.min(last)))
        };
        if let Some((at, i)) = exact.or_else(near) {
            self.shelf_at = at;
            self.shelf_mut().select(i);
        }
    }

    /// Notes the cart the shelf rests on, and writes it once the shelf has been left alone.
    fn note_browsed(&mut self) {
        if !matches!(self.phase, Phase::Shelf) {
            return;
        }
        let shelf = &self.shelves[self.shelf_at];
        let Some(cart) = shelf.1.carts.get(shelf.1.index) else {
            return;
        };
        let here = (Some(cart.stem.as_str()), Some(cart.platform), shelf.1.index);
        let kept = (
            self.state.browsed.as_deref(),
            self.state.browsed_platform,
            self.state.browsed_index,
        );
        if here != kept {
            self.state.browsed = Some(cart.stem.clone());
            self.state.browsed_platform = Some(cart.platform);
            self.state.browsed_index = shelf.1.index;
            self.browse_save_at = Some(self.now() + BROWSE_SAVE_MS);
        }
        if self.browse_save_at.is_some_and(|at| self.now() >= at) {
            self.flush_browsed();
        }
    }

    /// Writes the shelf's resting place now, if it changed since it was written.
    pub(crate) fn flush_browsed(&mut self) {
        if self.browse_save_at.take().is_some() {
            self.persist();
        }
    }

    /// The ROM of the cart the shelf rests on, while the shelf is what shows.
    pub fn browsed_rom(&self) -> Option<&std::path::Path> {
        // a tape's ROM is a folder: nothing to read ahead
        if !matches!(self.phase, Phase::Shelf) || self.on_media_shelf() {
            return None;
        }
        let shelf = self.shelf();
        shelf.carts.get(shelf.index).map(|c| c.rom.as_path())
    }

    pub(crate) fn shelf(&self) -> &Shelf {
        &self.shelves[self.shelf_at].1
    }

    pub(crate) fn shelf_mut(&mut self) -> &mut Shelf {
        &mut self.shelves[self.shelf_at].1
    }

    fn switch_shelf(&mut self, by: i32) {
        let Some(to) = self.next_shelf(by) else {
            return;
        };
        self.shelf_mut().release_hold();
        self.play_held = None;
        self.shelf_at = to;
        self.shelf_platform = cartridge_ui::Printed::default();
        self.pill_letter = None;
        self.shelf_named = None;
        self.name_pending = true;
    }

    fn jump_letter(&mut self, dir: i32) {
        let before = self.shelf().index;
        match dir > 0 {
            true => self.shelf_mut().jump_next_letter(),
            false => self.shelf_mut().jump_prev_letter(),
        }
        if self.shelf().index == before {
            return;
        }
        let Some(letter) = self.selected_stem().map(cartridge_store::initial) else {
            return;
        };
        if self.pill_letter != Some(letter) {
            self.shelf_platform = cartridge_ui::Printed::default();
        }
        self.pill_letter = Some(letter);
        self.shelf_named = None;
        self.name_pending = true;
    }

    /// The nearest shelf with something on it, going on from the one in front.
    pub(crate) fn next_shelf_with_carts(&self) -> Option<usize> {
        self.next_shelf(1)
    }

    fn next_shelf(&self, by: i32) -> Option<usize> {
        let n = self.shelves.len() as i32;
        (1..n)
            .map(|step| (self.shelf_at as i32 + by * step).rem_euclid(n) as usize)
            .find(|at| !self.shelves[*at].1.carts.is_empty())
    }

    fn seat_of(&self, stem: &str, platform: Option<Platform>) -> Option<(usize, usize)> {
        self.shelves
            .iter()
            .enumerate()
            .find_map(|(at, (_, shelf))| {
                shelf
                    .carts
                    .iter()
                    .position(|c| c.stem == stem && platform.is_none_or(|p| c.platform == p))
                    .map(|i| (at, i))
            })
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn wall_secs(&self) -> i64 {
        self.utc_secs() + i64::from(self.state.utc_offset_min) * 60
    }

    pub(crate) fn utc_secs(&self) -> i64 {
        self.power.as_ref().map_or_else(system_secs, |p| p.now())
    }

    pub fn set_cart_shadow(&mut self, face: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_shadow(face);
        }
    }

    pub fn set_cart_meshes(&mut self, meshes: CartMeshes) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_meshes(meshes);
        }
    }

    /// The black outline that backs a `model` cart not drawn as a model, on every shelf.
    pub fn set_model_shadow(&mut self, model: CartModel, face: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_model_shadow(model, face);
        }
    }

    pub fn set_gb_cart_shadows(&mut self, notched: TexId, rounded: TexId) {
        for (_, shelf) in &mut self.shelves {
            shelf.set_gb_shadow(GbShell::Notched, notched);
            shelf.set_gb_shadow(GbShell::Rounded, rounded);
        }
    }

    pub fn set_wallpaper(&mut self, face: TexId) {
        self.wallpaper = Some(face);
    }

    pub fn set_link_faces(&mut self, faces: LinkFaces) {
        self.link_faces = Some(faces);
    }

    /// What the bar across the top shows the handheld connected to: Bluetooth while it is on
    /// (none on a handheld without it), and SSH, with SFTP, while it is switched on and a
    /// network is joined.
    pub fn links(&self) -> Links {
        let joined = self.wifi.status().joined();
        Links {
            wifi: joined,
            bluetooth: self.bluetooth.present().then(|| self.bluetooth.enabled()),
            cheevos: self.state.cheevos.then(|| {
                matches!(
                    crate::cheevos::status(),
                    crate::cheevos::Status::SignedIn(_)
                )
            }),
        }
    }

    /// The top bar's clock, figure and bolt, baked in `chrome_colours().ink`.
    pub fn set_top_readouts(&mut self, readouts: Readouts) {
        self.top_readouts = readouts;
    }

    pub fn set_shelf_platform_face(&mut self, face: TexId, w: u32) {
        self.shelf_platform = cartridge_ui::Printed::new(face, w);
    }

    pub fn clear_shelf_platform(&mut self) {
        self.shelf_platform = cartridge_ui::Printed::default();
    }

    /// What the shelf's pill shows, over the title: the count while Five Games' games are picked,
    /// or the letter jumped to. The system's name is not shown: the carts say it.
    pub fn pill_text(&self) -> Option<String> {
        if let Some(n) = self.picking_count() {
            return Some(format!("PICK {n}/{}", cartridge_store::FOCUS_MAX));
        }
        self.pill_letter.map(|letter| letter.to_string())
    }

    /// How far below its place the shelf's pill is, in art pixels: it rises into place as a
    /// new system or letter is shown, and is out of sight while its face is still to come.
    pub(crate) fn pill_sink(&self) -> u32 {
        let Some(at) = self.shelf_named else {
            return cartridge_ui::kit::bar::SINK;
        };
        let t = self.now().saturating_sub(at) as f32 / PILL_IN_MS as f32;
        ((1.0 - ease(t.min(1.0))) * cartridge_ui::kit::bar::SINK as f32).round() as u32
    }

    pub fn shelf_platform_name(&self) -> Option<&'static str> {
        self.next_shelf(1)?;
        Some(self.shelves[self.shelf_at].0.name())
    }

    /// Moves to the screen `to`, the one shown now sliding away as it comes in.
    pub fn go(&mut self, to: Phase, dir: Dir) {
        let from = std::mem::replace(&mut self.phase, to);
        self.slide_from(from, dir);
    }

    /// Slides from `from` to the phase there is now, when a screen changed in place into
    /// another, as the Network screen does putting its keyboard up.
    pub(crate) fn slide_from(&mut self, from: Phase, dir: Dir) {
        self.slide = Some(Slide {
            from,
            dir,
            started: self.now(),
        });
    }

    /// Ends the slide under way, if there is one, as though its time were up: between two
    /// screens, or to or from a power screen.
    pub fn finish_slide(&mut self) {
        self.slide = None;
        self.power_slide = None;
    }

    /// The move between screens under way.
    pub fn slide(&self) -> Option<&Slide> {
        self.slide.as_ref()
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn carts(&self) -> impl Iterator<Item = &Cart> {
        self.shelves
            .iter()
            .flat_map(|(_, shelf)| shelf.carts.iter())
    }

    pub fn seated_cart(&self) -> Option<&Cart> {
        let stem = match &self.phase {
            Phase::Inserting { cart, .. }
            | Phase::Playing { cart }
            | Phase::Ejecting { cart, .. }
            | Phase::Polaroids { cart } => cart,
            Phase::Doze { cart: Some(cart) } => cart,
            _ => return None,
        };
        self.shelf().carts.iter().find(|c| c.stem == *stem)
    }

    /// Whether the card holds one game alone: the Apps shelf's diskettes, always there, are no
    /// games.
    pub fn single_cart(&self) -> bool {
        self.carts()
            .filter(|c| c.platform != Platform::Apps)
            .count()
            == 1
    }

    pub fn set_faces(&mut self, faces: Vec<TexId>) {
        let mut faces = faces.into_iter();
        for (_, shelf) in &mut self.shelves {
            let n = shelf.carts.len();
            shelf.set_faces(faces.by_ref().take(n).collect());
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Box<dyn Snapshot>) {
        self.snapshot = Some(snapshot);
    }

    pub fn set_core(&mut self, core: Core) {
        self.core = core;
    }

    pub fn set_platform(&mut self, platform: Platform) {
        self.platform = platform;
        if let Some(root) = &self.root {
            self.performance = crate::system_config::performance_for(root, platform);
        }
    }

    /// The CPU's cap for the game's system, as its Performance has it.
    pub fn cpu_khz(&self) -> Option<u32> {
        self.performance.cpu_khz(self.platform.cpu_khz())
    }

    pub fn set_named_core(&mut self, named: bool) {
        self.named_core = named;
    }

    pub fn set_video_mode(&mut self, mode: VideoMode) {
        self.video_mode = mode;
    }

    /// The screen look the game in the handheld is drawn through.
    pub fn look(&self) -> cartridge_gfx::Look {
        self.look
    }

    pub fn set_look(&mut self, look: cartridge_gfx::Look) {
        self.look = look;
    }

    /// SELECT+X: the next look for the game's system, kept for every game of it.
    fn next_look(&mut self) {
        let look = crate::shader::next_look(self.platform, self.look);
        self.look = look;
        if let Some(root) = self.root.clone() {
            if let Err(e) = crate::shader::write_shader(&root, self.platform, look) {
                eprintln!("cartridge: video: could not write shader.ini: {e}");
            }
        }
        self.hud.toast(Toast::Shader(look), self.now());
    }

    pub fn source_rect(&self) -> [f32; 4] {
        video_mode::source_rect(self.platform, self.video_mode)
    }

    pub fn screen(&self) -> video_mode::Screen {
        video_mode::screen(self.platform, self.video_mode)
    }

    /// The system of the cart in the handheld, or of the last one there.
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// The step the GPU's and the memory's floors are at: a game's system's, its menus and
    /// save states over it included, a video's, else the bottom.
    pub fn floor_step(&self) -> u8 {
        match &self.phase {
            Phase::Playing { .. } | Phase::Polaroids { .. } => {
                self.performance.floor_step(self.platform.floor_step())
            }
            Phase::Video(_) => Platform::Video.floor_step(),
            _ => 0,
        }
    }

    /// What the buttons the systems disagree about do, for the game in the handheld or the last
    /// one there: a PlayStation game has L2 and R2 and nothing rewinds it. SELECT+Y steps every
    /// system's picture size, SELECT+B every system's ghosting; only a handheld has a colour
    /// correction for SELECT+A.
    pub fn keys(&self) -> Keys {
        Keys {
            game_l2_r2: self.platform.game_owns_l2_r2(),
            rewind: self.platform.rewinds(),
            colour: self.platform.colour_correction(),
            ghosting: true,
            picture: true,
            repair: self.card_read_only,
            palette: self.platform == Platform::Gb,
        }
    }

    fn set_picture(&mut self, mode: VideoMode) {
        if self.video_mode == mode {
            return;
        }
        self.video_mode = mode;
        let (Some(root), Phase::Playing { .. }) = (self.root.clone(), &self.phase) else {
            return;
        };
        if let Err(e) = video_mode::write_video_mode(&root, self.platform, mode) {
            eprintln!("cartridge: video: could not write video_mode.ini: {e}");
        }
    }

    pub fn set_link_loaded(&mut self, serial: &'static str) {
        self.link_loaded = Some(serial);
    }

    pub fn link_mode(&self, stem: &str) -> (LinkKind, &'static str) {
        let Some((cart, auto)) = self.auto_link(stem) else {
            return (LinkKind::Cable, "auto");
        };
        let chosen = self.link_choices.get(stem).copied().unwrap_or(auto);
        (chosen, serial_option(chosen, auto, &cart.code, &cart.title))
    }

    pub fn link_active(&self) -> bool {
        self.link.is_some()
    }

    pub fn begin_link(&mut self, client_id: u16) {
        self.link = Some(LinkSession {
            client_id,
            lost_at: None,
        });
        self.sync_link_badge();
    }

    pub fn link_client_id(&self) -> Option<u16> {
        self.link.as_ref().map(|s| s.client_id)
    }

    pub fn may_rewind(&self) -> bool {
        !self.link_active()
    }

    pub fn may_load_state(&self) -> bool {
        !self.link_active()
    }

    /// R2 in a DS game: the next screen layout, kept as the options menu keeps it and handed to
    /// the core at once.
    fn cycle_layout(&mut self) {
        const KEY: &str = "dsperate_layout";
        const LAYOUTS: [&str; 6] = [
            "Top Dominant",
            "Top Only",
            "Bottom Only",
            "Vertical",
            "Horizontal",
            "Picture in Picture",
        ];
        let kept = self.root.as_deref().and_then(|root| {
            cartridge_store::ini::value(root, crate::core_options::CORE_OPTIONS_FILE, KEY)
        });
        let at = LAYOUTS
            .iter()
            .position(|l| Some(*l) == kept.as_deref())
            .unwrap_or(0);
        let next = LAYOUTS[(at + 1) % LAYOUTS.len()];
        if let Some(root) = self.root.as_deref() {
            if let Err(e) =
                cartridge_store::ini::write(root, crate::core_options::CORE_OPTIONS_FILE, KEY, next)
            {
                eprintln!("cartridge: {}: {e}", crate::core_options::CORE_OPTIONS_FILE);
            }
        }
        self.core_option_pending = Some((KEY.to_string(), next.to_string()));
    }

    pub fn may_fast_forward(&self) -> bool {
        !self.link_active()
    }

    pub fn end_link(&mut self) {
        self.link = None;
        self.link_player = None;
        self.sync_link_badge();
        self.radio.ask(RadioJob::Down);
        self.radio.ask(RadioJob::Cool);
    }

    pub fn peer_lost(&mut self) {
        if matches!(self.game_menu, Some(GameMenu::Linked { .. })) {
            self.game_menu = None;
        }
        let now = self.now();
        if let Some(session) = &mut self.link {
            session.lost_at.get_or_insert(now);
        }
        self.sync_link_badge();
    }

    pub fn bios_mismatch(&mut self) {
        if !self.link_active() {
            return;
        }
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::BiosMismatch, self.now());
        self.unplug(role);
    }

    pub fn peer_ended(&mut self) {
        if !self.link_active() {
            return;
        }
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::PeerEnded, self.now());
        self.unplug(role);
    }

    pub fn link_badge(&self) -> LinkBadge {
        self.hud.link()
    }

    fn sync_link_badge(&mut self) {
        let badge = match &self.link {
            None => LinkBadge::Off,
            Some(s) => match (s.client_id == 0, s.lost_at.is_some()) {
                (true, false) => LinkBadge::Hosting,
                (false, false) => LinkBadge::Joined,
                (true, true) => LinkBadge::HostingLost,
                (false, true) => LinkBadge::JoinedLost,
            },
        };
        self.hud.set_link(badge);
    }

    pub fn take_sfx(&mut self) -> Option<Sfx> {
        self.sfx.take()
    }

    /// Asks the motor for a buzz of `ms`, as the launcher does for a tick or a thump.
    pub fn buzz_for(&mut self, ms: Millis) {
        self.buzz = Some(ms);
    }

    pub fn take_buzz(&mut self) -> Option<Millis> {
        self.buzz.take()
    }

    /// Ticks the motor when the cart in the middle of the shelf changes under the player.
    fn tick_shelf_buzz(&mut self) {
        let Some(shelf) = self.shelves.get(self.shelf_at) else {
            return;
        };
        let spot = (self.shelf_at, shelf.1.index);
        let was = std::mem::replace(&mut self.spot, spot);
        if matches!(self.phase, Phase::Shelf) && was.0 != usize::MAX && was != spot {
            self.buzz = Some(SHELF_BUZZ_MS);
        }
    }

    pub fn set_power(&mut self, mut power: Power) {
        if power.supports_high_refresh() && !power.set_high_refresh(self.state.high_refresh) {
            self.state.high_refresh = false;
        }
        power.set_backlight(self.state.brightness);
        self.headphones = power.headphones();
        self.hud.set_headphones(self.headphones || self.external);
        let secs = power.now();
        if matches!(self.phase, Phase::SetClock { .. }) || secs < CLOCK_FLOOR {
            self.phase = clock_screen(secs, 0, false);
            self.slide = None;
        }
        if let Some(result) = power.take_repair_result() {
            let said = match result {
                RepairResult::Repaired | RepairResult::Clean => Toast::CardRepaired,
                RepairResult::Failed => Toast::CardRepairFailed,
            };
            self.hud.toast(said, self.now());
        }
        self.power = Some(power);
        self.battery_at = self.now();
        self.charge_at = self.now();
        self.last_led = None;
    }

    /// The CPU held to `khz`, or let run at its top.
    pub fn set_cpu_cap(&mut self, khz: Option<u32>) {
        if let Some(power) = self.power.as_mut() {
            power.set_cpu_cap(khz);
        }
    }

    pub fn set_rumble(&mut self, strength: u16) {
        if let Some(power) = &mut self.power {
            power.set_rumble(strength);
        }
    }

    pub fn rumble_enabled(&self) -> bool {
        self.state.rumble
    }

    /// How hard the motor runs while it buzzes, at the strength Settings has: the motor knows
    /// only on and off, so LOW and MED are it on for 35 and 60 % of the time.
    pub fn rumble_strength(&self) -> u16 {
        match self.state.rumble_level {
            1 => (u32::from(u16::MAX) * 35 / 100) as u16,
            2 => (u32::from(u16::MAX) * 60 / 100) as u16,
            _ => u16::MAX,
        }
    }

    pub fn ff_speed(&self) -> u8 {
        self.state.ff_speed
    }

    pub fn ff_sound(&self) -> bool {
        self.state.ff_sound
    }

    pub fn colour_correction(&self) -> bool {
        self.state.colour_correction
    }

    pub fn lcd_ghosting(&self) -> bool {
        self.state.lcd_ghosting
    }

    /// The frontend blends each frame with the last: a TV system's game, with TV ghosting on.
    /// The handhelds' cores blend their own.
    pub fn frame_blend(&self) -> bool {
        !self.platform.lcd_ghosting() && self.state.tv_ghosting
    }

    /// The ghosting SELECT+B switches for the game in the handheld: its core's LCD ghosting
    /// for a handheld, the frontend's blend for a TV system.
    pub fn ghosting_on(&self) -> bool {
        if self.platform.lcd_ghosting() {
            self.state.lcd_ghosting
        } else {
            self.state.tv_ghosting
        }
    }

    /// Whether the panel runs at 120 Hz now.
    pub fn high_refresh(&self) -> bool {
        self.power.as_ref().is_some_and(Power::high_refresh_enabled)
    }

    pub fn powering_off(&self) -> bool {
        self.powering_off
    }

    pub fn ready_to_power_off(&self) -> bool {
        self.powering_off && self.now() >= self.act_at
    }

    pub fn ready_to_restart(&self) -> bool {
        self.restarting && self.now() >= self.act_at
    }

    pub fn ready_to_repair(&self) -> bool {
        self.repairing && self.now() >= self.act_at
    }

    pub fn shutting_down(&self) -> bool {
        self.powering_off || self.restarting || self.repairing
    }

    /// Hands the handheld to the card repair, which reboots it; nothing comes back.
    pub fn repair(&mut self) {
        self.settle_saves();
        if let Some(power) = &mut self.power {
            power.repair_card();
        }
    }

    /// Whether the card is mounted read-only, as found at the last look.
    pub fn card_read_only(&self) -> bool {
        self.card_read_only
    }

    /// Looks whether the card has turned read-only, and while it is, says so and how to repair
    /// it, at every look.
    fn look_at_the_card(&mut self) {
        self.card_read_only = self.power.as_ref().is_some_and(|p| p.card_read_only());
        if self.card_read_only && !self.shutting_down() {
            self.hud.toast(Toast::CardReadOnly, self.now());
        }
    }

    pub fn restarting(&self) -> bool {
        self.restarting
    }

    /// A cable went into the HDMI port or out of it: the game is saved where it stands and
    /// cartridge ends, and BaseOS starts it again, whose launcher puts the output where the
    /// cable is, and the game comes back as after any restart.
    fn restart_for_cable(&mut self) {
        // an output hdmi.sh could not switch would have this loop: once in half a minute at most
        let marker = std::path::Path::new("/run/cartridge-hotplug");
        let recent = std::fs::metadata(marker)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|ago| ago < std::time::Duration::from_secs(30));
        if recent {
            return;
        }
        let _ = std::fs::write(marker, "");
        eprintln!("cartridge: hdmi: the cable changed, starting again");
        self.close_game_menu();
        self.save_video_place();
        self.save_music_place();
        self.flush_resume();
        self.persist();
        std::process::exit(0);
    }

    pub fn restart(&mut self) {
        self.settle_saves();
        if let Some(power) = &mut self.power {
            power.restart();
        }
    }

    pub fn core_picker(&self) -> Option<Core> {
        self.core_picker.map(|p| p.seat())
    }

    pub fn core_picker_chip(&self) -> Option<Chip> {
        self.core_picker.map(|p| p.chip(self.now()))
    }

    /// Whether a screen over the game holds it paused: the link screen or the DISC screen.
    pub fn game_menu_open(&self) -> bool {
        self.game_menu.is_some()
            || self.disc_screen.is_some()
            || self.core_options.is_some()
            || self.guide.is_some()
    }

    pub fn game_menu(&self) -> Option<GameMenu> {
        self.game_menu
    }

    pub fn take_link_transport(&mut self) -> Option<(u16, Box<dyn LinkChannel>)> {
        self.link_transport.take()
    }

    pub fn take_link_reload(&mut self) -> Option<(String, &'static str)> {
        self.link_reload.take()
    }

    pub fn link_player(&self) -> Option<u8> {
        self.link_player
    }

    pub fn take_colour_correction(&mut self) -> Option<bool> {
        self.colour_pending.take()
    }

    /// The colours a Game Boy only game is opened in.
    pub fn gb_palette(&self) -> GbColors {
        self.state.gb_palette
    }

    /// Whether the game was opened in a named palette, which another can then replace live.
    pub fn set_palette_live(&mut self, live: bool) {
        self.palette_live = live;
        self.palette_pending = None;
    }

    pub fn take_palette(&mut self) -> Option<GbPalette> {
        self.palette_pending.take()
    }

    /// SELECT+R2 or SELECT+L2 in a Game Boy game: the next or the last palette, kept. A game
    /// opened in a named palette takes another at once; Auto, or a palette for a game opened in
    /// Auto, waits for the next start, as the toast says.
    fn step_palette(&mut self, next: bool) {
        if !matches!(self.phase, Phase::Playing { .. }) || self.platform != Platform::Gb {
            return;
        }
        let from = self.state.gb_palette;
        let to = if next { from.next() } else { from.prev() };
        self.state.gb_palette = to;
        self.persist();
        let now = match to {
            GbColors::Palette(p) if self.palette_live => {
                self.palette_pending = Some(p);
                true
            }
            _ => false,
        };
        self.hud.toast(Toast::Palette(to, now), self.now());
    }

    pub fn take_lcd_ghosting(&mut self) -> Option<bool> {
        self.ghosting_pending.take()
    }

    pub fn core(&self) -> Core {
        self.core
    }

    pub fn link_reload_done(&mut self) {
        let Some(reload) = self.reload.take() else {
            return;
        };
        if reload.fallback {
            self.link_choices.insert(reload.stem, reload.from);
            self.close_game_menu();
            return self.refuse();
        }
        if reload.cancelled {
            return self.close_game_menu();
        }
        let since = match self.game_menu {
            Some(GameMenu::Working { since, .. }) => since,
            _ => self.now(),
        };
        self.start_link_from(
            LinkStarter::spawn(reload.role.role(), link_port()),
            reload.role.client_id(),
            since,
        );
    }

    pub fn link_reload_failed(&mut self) {
        let Some(mut reload) = self.reload.take() else {
            return;
        };
        if !reload.fallback {
            self.link_reload = Some((reload.stem.clone(), reload.from_serial));
            reload.fallback = true;
            self.reload = Some(reload);
            return;
        }
        self.link_choices.insert(reload.stem, reload.from);
        self.refuse_seated();
    }

    /// The selected game's name as the shelf prints it under the row: its file's name without
    /// its tags.
    pub fn selected_title(&self) -> Option<String> {
        let title = self
            .selected_stem()
            .map(cartridge_store::clean_title_full)?;
        Some(match self.selected_picked() {
            true => format!("+ {title}"),
            false => title,
        })
    }

    pub fn set_shelf_title_face(&mut self, face: TexId, w: u32) {
        self.shelf_title = cartridge_ui::Printed::new(face, w);
    }

    pub fn clear_shelf_title(&mut self) {
        self.shelf_title = cartridge_ui::Printed::default();
    }

    /// The cart the shelf rests on.
    pub fn selected_cart(&self) -> Option<&Cart> {
        self.shelf().carts.get(self.shelf().index)
    }

    pub fn selected_stem(&self) -> Option<&str> {
        self.shelf()
            .carts
            .get(self.shelf().index)
            .map(|c| c.stem.as_str())
    }

    pub fn battery(&self) -> Option<Battery> {
        self.battery
    }

    pub fn poweroff(&mut self) {
        self.settle_saves();
        if let Some(power) = &mut self.power {
            power.poweroff();
        }
    }

    pub fn apply(&mut self, action: Action) {
        self.last_input_at = self.now();
        match action {
            Action::LidClose => self.lid_closed = true,
            Action::LidOpen => self.lid_closed = false,
            // a button on a handheld that slept by itself wakes it, the press woken by going
            // no further
            Action::GbaDown(_) if self.dozed_idle && !self.lid_closed => {
                return self.wake();
            }
            _ => {}
        }
        if self.screen_off {
            return self.screen_off_input(action);
        }
        let taken = self.opening_takes(action) || self.start_notice_takes(action);
        self.press_ends_boot_fade(action);
        if taken {
            return;
        }
        match self.power_screen {
            Some(PowerScreen::Menu(_)) => match action {
                Action::LidClose if self.plays_on_with_the_lid_shut() => {
                    return self.set_screen_off(true);
                }
                Action::LidClose => return self.doze(),
                Action::LidOpen => return self.wake(),
                _ => return self.power_input(action),
            },
            // nothing can be pressed while the handheld goes down
            Some(PowerScreen::Going(_)) => return,
            None => {}
        }
        match action {
            Action::LidClose if self.plays_on_with_the_lid_shut() => {
                return self.set_screen_off(true);
            }
            Action::LidClose => return self.doze(),
            Action::LidOpen => return self.wake(),
            Action::PowerPress => {
                if self.link_active() {
                    self.end_link();
                    return;
                }
                self.woke_on_press = matches!(self.phase, Phase::Doze { .. });
                if self.woke_on_press {
                    self.wake();
                }
                return self.flush_resume();
            }
            Action::PowerTap => return self.power_press(),
            // in a game POWER held saves it where it is and powers off at once; the power menu
            // is the shelf's and the menus'. A link session is refused, as the menu was: going
            // down would end the other player's game too
            Action::PowerHold if matches!(self.phase, Phase::Playing { .. }) => {
                if self.link_active() {
                    return self.refuse();
                }
                self.flush_resume();
                return self.begin_power_off();
            }
            Action::PowerHold => return self.open_power_menu(),
            Action::PowerOff => return,
            _ => {}
        }
        let clock = matches!(self.phase, Phase::SetClock { .. });
        if !clock && self.adjust(action) {
            return;
        }
        // A press during a slide ends it, then acts on the screen it arrived at. A release
        // does not: a tap's own release, or the one SELECT hands the game after its tap,
        // would end the slide its press began.
        if !matches!(action, Action::GbaUp(_)) {
            self.finish_slide();
        }
        if clock {
            return self.clock_input(action);
        }
        match action {
            Action::GbaUp(Btn::Left) => self.shelf_mut().release_left(),
            Action::GbaUp(Btn::Right) => self.shelf_mut().release_right(),
            _ => {}
        }
        if self.game_menu.is_some() {
            return self.game_menu_input(action);
        }
        if self.disc_screen.is_some() {
            return self.disc_input(action);
        }
        if self.core_options.is_some() {
            return self.core_options_input(action);
        }
        if self.guide.is_some() {
            return self.guide_input(action);
        }
        let now = self.now();
        match self.phase {
            Phase::Shelf if self.picking.is_some() => match action {
                Action::GbaDown(Btn::A | Btn::B | Btn::Start) => self.picking_input(action),
                Action::GbaDown(Btn::Up) => self.jump_letter(-1),
                Action::GbaDown(Btn::Down) => self.jump_letter(1),
                Action::ShelfLeft | Action::GbaDown(Btn::Left) => self.shelf_mut().hold_left(now),
                Action::ShelfRight | Action::GbaDown(Btn::Right) => {
                    self.shelf_mut().hold_right(now)
                }
                Action::GbaDown(Btn::L1) => self.switch_shelf(-1),
                Action::GbaDown(Btn::R1) => self.switch_shelf(1),
                _ => {}
            },
            Phase::Shelf if self.shell_screen.is_some() => self.shell_input(action),
            Phase::Shelf => match action {
                Action::GbaDown(Btn::Y) if self.core_picker.is_none() => self.open_shell_screen(),
                Action::GbaDown(Btn::B) if self.on_media_shelf() => self.leave_tape(),
                _ if self.core_picker.is_some() => self.core_picker_input(action),
                // START is the settings button on the shelf; MENU opens nothing here
                Action::GbaDown(Btn::Start) => self.open_settings(),
                Action::SelectTap => self.open_system(),
                Action::GbaDown(Btn::Up) => self.jump_letter(-1),
                Action::GbaDown(Btn::Down) => self.jump_letter(1),
                Action::ShelfLeft | Action::GbaDown(Btn::Left) => self.shelf_mut().hold_left(now),
                Action::ShelfRight | Action::GbaDown(Btn::Right) => {
                    self.shelf_mut().hold_right(now)
                }
                Action::GbaDown(Btn::A) => self.play_held = Some(now),
                Action::GbaUp(Btn::A) => {
                    if self.play_held.take().is_some() {
                        self.insert(false);
                    }
                }
                Action::Insert => self.insert(false),
                Action::GbaDown(Btn::L1) => self.switch_shelf(-1),
                Action::GbaDown(Btn::R1) => self.switch_shelf(1),
                _ => {}
            },
            Phase::Inserting { .. } if action == Action::Eject => self.eject(),
            Phase::Playing { .. } => match action {
                Action::Eject => self.eject(),
                Action::GameMenu => self.game_menu_shortcut(),
                Action::QuickMenu => self.open_guide(),
                Action::Polaroids => self.open_polaroids(),
                Action::SaveState => self.save_state(),
                Action::LoadState => self.load_newest(),
                Action::RewindStart if !self.may_rewind() => self.refuse(),
                // a DS game has no fast forward, R2 goes round the screen layouts instead
                Action::FfStart if self.platform == Platform::Nds => self.cycle_layout(),
                Action::FfStart if !self.may_fast_forward() => self.refuse(),
                _ => {}
            },
            Phase::Polaroids { .. } => match action {
                Action::ShelfLeft | Action::GbaDown(Btn::Left) => self.flick(Polaroids::left),
                Action::ShelfRight | Action::GbaDown(Btn::Right) => self.flick(Polaroids::right),
                Action::GbaDown(Btn::A) => self.load_selected(),
                Action::GbaDown(Btn::B) | Action::Polaroids => self.close_polaroids(),
                _ => {}
            },
            Phase::About => self.about_input(action),
            Phase::App(_) => self.app_input(action),
            Phase::Settings { row } => self.settings_input(row, action),
            Phase::Network(_) => self.network_input(action),
            Phase::Bluetooth(_) => self.bluetooth_input(action),
            Phase::Info(_) => self.info_input(action),
            Phase::Labels(_) => self.labels_input(action),
            Phase::Cheevos(_) => self.cheevos_input(action),
            Phase::Background(_) => self.background_input(action),
            Phase::Equalizer(_) => self.equalizer_input(action),
            Phase::Sleep(_) => self.sleep_input(action),
            Phase::System(_) => self.system_input(action),
            Phase::Music(_) => self.music_input(action),
            Phase::Video(_) => self.video_input(action),
            Phase::Pictures(_) => self.pictures_input(action),
            Phase::Reader => self.reader_input(action),
            _ => {}
        }
    }

    /// What the shelf is drawn over now.
    pub fn backdrop(&self) -> Backdrop {
        Backdrop::resolve(
            self.state.backdrop,
            self.state.backdrop_moving,
            self.state.backdrop_colour,
            self.wallpaper.is_some(),
        )
    }

    /// The backdrop colour the kit's faces are drawn in, as an index in BACKDROP_COLOURS: a sync
    /// keys its faces on it, so a new colour in Settings > Theme re-tints every screen.
    pub fn palette_colour(&self) -> u8 {
        self.state.backdrop_colour
    }

    /// The kit's colours for the backdrop colour the player picked, wallpaper or not.
    pub fn palette(&self) -> &'static cartridge_ui::kit::palette::Palette {
        cartridge_ui::kit::palette::palette(self.palette_colour())
    }

    /// The font the bar's actions write their big words in: the bar's sync keys their faces on
    /// it, so a new font in Settings > Theme redraws the bar at once.
    pub fn font(&self) -> Font {
        match self.state.font {
            cartridge_store::Font::Bold => Font::Bold,
            cartridge_store::Font::Thin => Font::Thin,
        }
    }

    /// What the shelf's top bar is drawn in: the card's theme.txt when it has one,
    /// or else the kit's palette, so a new colour in Settings > Theme re-tints them too.
    pub fn chrome_colours(&self) -> ChromeColours {
        match &self.theme {
            Some(theme) => ChromeColours::themed(theme),
            None => ChromeColours::of(self.palette()),
        }
    }

    /// Draws the shelf's chrome in the card's own colours, as a Config/theme.txt does.
    pub fn set_theme(&mut self, theme: Option<Theme>) {
        self.theme = theme;
    }

    /// The pattern the frontend should make a picture of, when the background is one.
    pub fn backdrop_pattern(&self) -> Option<(BackdropStyle, u8)> {
        let b = self.backdrop();
        b.style.patterned().then_some((b.style, b.colour))
    }

    pub fn set_backdrop_face(&mut self, tex: TexId, w: u32, style: BackdropStyle, colour: u8) {
        self.backdrop_face = Some((tex, w, style, colour));
    }

    pub(crate) fn draw_background(&self, out: &mut Vec<Draw>) {
        let b = self.backdrop();
        match (b.style, self.backdrop_face) {
            (BackdropStyle::Wallpaper, _) => draw_backdrop(self.wallpaper, out),
            (style, Some((tex, w, built, colour)))
                if style.patterned() && built == style && colour == b.colour =>
            {
                draw_pattern((tex, w), backdrop_shift(style, b.moving, self.now()), out);
            }
            _ => draw_solid(b.colour, out),
        }
    }

    /// How closely the radio is watched: the Network screen, and SSH opened from it, keep what
    /// X's scans found, Settings names the network joined, and the shelf's top bar and Labels
    /// only need to know whether there is one.
    pub fn wifi_watch(&self) -> Watch {
        match self.phase {
            Phase::Network(_) | Phase::Info(_) => Watch::Networks,
            Phase::Settings { .. } => Watch::Status,
            Phase::Shelf
            | Phase::Inserting { .. }
            | Phase::Ejecting { .. }
            | Phase::Labels(_)
            | Phase::Cheevos(_) => Watch::Glance,
            _ => Watch::Idle,
        }
    }

    /// RetroAchievements is switched on.
    pub fn cheevos_on(&self) -> bool {
        self.state.cheevos
    }

    /// Wi-Fi has a network joined.
    pub(crate) fn online(&self) -> bool {
        self.wifi.status().joined()
    }

    /// The carts with no label, and the PlayStation discs with none, for a sync to look up.
    pub(crate) fn label_wants(&self) -> Vec<Want> {
        crate::label_sync::wants(self.root.as_deref(), self.carts())
    }

    /// Puts each label a sync saved on its cart, for the frontend to redraw the cart with.
    fn take_labels(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        for (platform, stem) in self.labels.take_fresh() {
            let path = crate::label_sync::label_path(&root, platform, &stem);
            let mine = |c: &&mut Cart| c.platform == platform && c.stem == stem;
            let Some(cart) = self
                .shelves
                .iter_mut()
                .find_map(|(_, s)| s.carts.iter_mut().find(mine))
            else {
                continue;
            };
            // a later disc's label, saved under the disc's own name, leaves the game's as it was
            if path.is_file() {
                cart.label = Some(path.clone());
                if let Some(kept) = self.all_carts.iter_mut().find(mine) {
                    kept.label = Some(path);
                }
            }
            self.stale_faces.push((platform, stem));
        }
    }

    /// The carts whose faces must be drawn again, with the faces they are drawn on now.
    pub fn take_stale_faces(&mut self) -> Vec<(Cart, TexId)> {
        let stale = std::mem::take(&mut self.stale_faces);
        self.faces_of(stale)
    }

    /// The carts named, with the faces they are drawn on now.
    pub fn faces_of(&self, carts: Vec<(Platform, String)>) -> Vec<(Cart, TexId)> {
        carts
            .into_iter()
            .filter_map(|(platform, stem)| {
                let (cart, face) = self
                    .shelves
                    .iter()
                    .find_map(|(_, s)| s.find_of(platform, &stem))?;
                Some((cart.clone(), face?))
            })
            .collect()
    }

    /// The face the cart `stem` of `platform` is drawn on now.
    pub fn face_of(&self, platform: Platform, stem: &str) -> Option<TexId> {
        self.shelves
            .iter()
            .find_map(|(_, s)| s.find_of(platform, stem))?
            .1
    }

    /// Every cart, the shelf in view first and on each shelf the carts nearest its picked one
    /// first, either way round: the order a boot draws their labels in, so the ones on screen
    /// come first.
    pub fn carts_nearest_first(&self) -> Vec<&Cart> {
        let n = self.shelves.len();
        let mut carts = Vec::new();
        for (_, shelf) in self.shelves.iter().cycle().skip(self.shelf_at).take(n) {
            let len = shelf.carts.len();
            let mut row: Vec<(usize, &Cart)> = shelf.carts.iter().enumerate().collect();
            row.sort_by_key(|(i, _)| {
                let d = i.abs_diff(shelf.index);
                d.min(len - d)
            });
            carts.extend(row.into_iter().map(|(_, c)| c));
        }
        carts
    }

    pub fn set_label_jobs(&mut self, jobs: Box<dyn LabelJobs>) {
        let account = self.labels.account().cloned();
        self.labels = Labels::new(jobs, account);
    }

    pub fn labels(&self) -> &Labels {
        &self.labels
    }

    pub fn set_wifi_jobs(&mut self, jobs: Box<dyn WifiJobs>) {
        self.wifi = Wifi::new(jobs);
        self.wifi.start(self.state.wifi);
    }

    pub fn wifi(&self) -> &Wifi {
        &self.wifi
    }

    pub fn wifi_summary(&self) -> Summary {
        self.wifi.summary()
    }

    pub fn apply_at(&mut self, action: Action, now: Millis) {
        self.clock = now as f64;
        self.apply(action);
    }

    pub(crate) fn adjust(&mut self, action: Action) -> bool {
        if action == Action::MuteToggle {
            self.mute_toggle();
            return true;
        }
        if action == Action::ColourCorrectionToggle {
            self.toggle_colour_correction();
            let said = match self.state.colour_correction {
                true => Toast::ColourOn,
                false => Toast::ColourOff,
            };
            self.hud.toast(said, self.now());
            return true;
        }
        if let Action::PaletteNext | Action::PalettePrev = action {
            self.step_palette(action == Action::PaletteNext);
            return true;
        }
        if action == Action::RepairCard {
            self.begin_repair();
            return true;
        }
        if action == Action::PerfOverlay {
            self.perf = match self.perf {
                Some(_) => None,
                None => Some(crate::perf_overlay::PerfMeter::default()),
            };
            return true;
        }
        if action == Action::LcdGhostingToggle {
            self.toggle_ghosting();
            let said = match self.ghosting_on() {
                true => Toast::GhostingOn,
                false => Toast::GhostingOff,
            };
            self.hud.toast(said, self.now());
            return true;
        }
        if action == Action::ShaderNext {
            if !matches!(self.phase, Phase::Playing { .. }) {
                return false;
            }
            self.next_look();
            return true;
        }
        if action == Action::PictureToggle {
            if !matches!(self.phase, Phase::Playing { .. }) {
                return false;
            }
            let mode = self.video_mode.next();
            let handheld = self.platform.colour_correction();
            let said = match (mode, handheld) {
                (VideoMode::Actual, false) => Toast::PictureActual,
                (VideoMode::Aspect, false) => Toast::PictureAspect,
                (VideoMode::Actual, true) => Toast::PictureOriginal,
                (VideoMode::Aspect, true) => Toast::PictureFit,
                (VideoMode::Stretch, _) => Toast::PictureStretch,
            };
            self.set_picture(mode);
            self.hud.toast(said, self.now());
            return true;
        }
        let s = &self.state;
        let (kind, value) = match action {
            Action::BrightnessUp => (HudKind::Brightness, up(s.brightness, 1, BRIGHTNESS_MAX)),
            Action::BrightnessDown => (HudKind::Brightness, s.brightness.saturating_sub(1)),
            Action::BlueLightUp => (HudKind::BlueLight, up(s.blue_light, 1, BLUE_LIGHT_MAX)),
            Action::BlueLightDown => (HudKind::BlueLight, s.blue_light.saturating_sub(1)),
            Action::VolumeUp => (HudKind::Volume, up(self.level(), VOLUME_STEP, VOLUME_MAX)),
            Action::VolumeDown => (HudKind::Volume, self.level().saturating_sub(VOLUME_STEP)),
            _ => return false,
        };
        if kind == HudKind::Volume {
            self.remember_volume();
        }
        let level = match kind {
            HudKind::Brightness => &mut self.state.brightness,
            HudKind::BlueLight => &mut self.state.blue_light,
            HudKind::Volume if self.external => &mut self.state.volume_ext,
            HudKind::Volume if self.headphones => &mut self.state.volume_hp,
            HudKind::Volume => &mut self.state.volume,
            HudKind::Rewind => return false,
        };
        let moved = *level != value;
        *level = value;
        let unmuted = kind == HudKind::Volume && std::mem::take(self.muted_mut());
        let (shown, now) = (self.hud_value(kind, value), self.now());
        self.hud.show(kind, shown, self.muted(), now);
        if let (HudKind::Brightness, Some(power)) = (kind, &mut self.power) {
            power.set_backlight(value);
        }
        if kind == HudKind::Brightness && moved {
            self.glow_sticks();
        }
        if moved || unmuted {
            self.persist();
        }
        true
    }

    fn remember_volume(&mut self) {
        if self.vol_before.len() == 2 {
            self.vol_before.remove(0);
        }
        self.vol_before
            .push((self.level(), self.muted(), self.now()));
    }

    fn mute_toggle(&mut self) {
        let now = self.now();
        if let Some((volume, muted, _)) = self
            .vol_before
            .iter()
            .find(|(_, _, at)| now.saturating_sub(*at) <= MUTE_CHORD_MS)
            .copied()
        {
            *self.level_mut() = volume;
            *self.muted_mut() = muted;
        }
        self.vol_before.clear();
        let muted = !self.muted();
        *self.muted_mut() = muted;
        self.hud
            .show(HudKind::Volume, self.output_volume(), muted, now);
        self.persist();
    }

    fn hud_value(&self, kind: HudKind, value: u8) -> u8 {
        match kind {
            HudKind::Volume => self.output_volume(),
            _ => value,
        }
    }

    pub fn show_rewind(&mut self, fill: u8) {
        let now = self.now();
        self.hud.show(HudKind::Rewind, fill, false, now);
    }

    pub fn hide_rewind(&mut self) {
        self.hud.release_rewind();
    }

    /// Fast forward as `ff`, its badge saying the speed Settings sets.
    pub fn set_ff(&mut self, ff: FfState) {
        self.hud.set_ff(ff, self.state.ff_speed);
    }

    pub fn ff_badge(&self) -> Option<CornerBadge> {
        self.hud.ff_badge()
    }

    pub fn blue_light(&self) -> u8 {
        self.state.blue_light
    }

    pub fn brightness(&self) -> u8 {
        self.state.brightness
    }

    /// Says that the sound goes to something plugged in or paired, or no longer does.
    pub fn set_external(&mut self, on: bool) {
        self.external = on;
        self.hud.set_headphones(self.headphones || on);
    }

    pub fn volume(&self) -> u8 {
        self.level()
    }

    pub(crate) fn level(&self) -> u8 {
        if self.external {
            self.state.volume_ext
        } else if self.headphones {
            self.state.volume_hp
        } else {
            self.state.volume
        }
    }

    fn level_mut(&mut self) -> &mut u8 {
        if self.external {
            &mut self.state.volume_ext
        } else if self.headphones {
            &mut self.state.volume_hp
        } else {
            &mut self.state.volume
        }
    }

    pub fn muted(&self) -> bool {
        if self.external {
            self.state.muted_ext
        } else if self.headphones {
            self.state.muted_hp
        } else {
            self.state.muted
        }
    }

    fn muted_mut(&mut self) -> &mut bool {
        if self.external {
            &mut self.state.muted_ext
        } else if self.headphones {
            &mut self.state.muted_hp
        } else {
            &mut self.state.muted
        }
    }

    pub fn output_volume(&self) -> u8 {
        if self.muted() {
            0
        } else {
            self.level()
        }
    }

    /// The level the sound is played at, as the audio's squared curve takes it: the same as the
    /// gauge's for the speaker and the headphone jack, whose own amps are what is turned down. A
    /// sound card, headphones or a monitor that is plugged in is quiet at the speaker's curve (a
    /// DAC's output is a line's) and asks for 1.6 times the level, which is 8 dB more gain at the
    /// same step and above 100, more than the sound as it is, at the top: the squared curve's
    /// steps stay as audible as the speaker's, and the audio eases what comes out too loud.
    pub fn playback_volume(&self) -> u8 {
        let level = self.output_volume();
        if !self.external {
            return level;
        }
        (f32::from(level.min(100)) * EXTERNAL_BOOST).round() as u8
    }

    pub fn hud_icon(&self) -> GaugeIcon {
        self.hud.glyph()
    }

    pub fn now(&self) -> Millis {
        self.clock as Millis
    }

    fn flick(&mut self, step: fn(&mut Polaroids)) {
        if let Some(p) = &mut self.polaroids {
            step(p);
        }
    }

    /// The performance overlay read again, with `game_frames` the frames a core has made so far
    /// when a game plays.
    pub fn perf_tick(&mut self, game_frames: Option<u64>) {
        let now = self.now();
        let game = matches!(self.phase, Phase::Playing { .. });
        let mode = game.then(|| self.performance.text());
        let frames = match game_frames.filter(|_| game) {
            Some(n) => n,
            None => self.ui_frames,
        };
        if let Some(perf) = &mut self.perf {
            perf.tick(now, frames, game && game_frames.is_some(), mode);
        }
    }

    /// The overlay's lines while it is shown.
    pub fn perf_lines(&self) -> Option<crate::perf_overlay::PerfLines> {
        self.perf.as_ref().map(|p| p.lines().clone())
    }

    pub fn set_perf_panel(&mut self, panel: Lone) {
        self.perf_panel = Some(panel);
    }

    /// The overlay in the top left corner, under the bar across the top where it shows: drawn
    /// by the frontend after everything else, the achievements' notices too, so it can always be
    /// read.
    pub fn draw_perf(&self, out: &mut Vec<Draw>) {
        let (Some(_), Some(panel)) = (&self.perf, self.perf_panel) else {
            return;
        };
        let px = SPRITE_PX as f32;
        let y = self.top_bar_reach().max(0.0) + 4.0 * px;
        out.push(cartridge_ui::kit::pixel::quad(panel.tex, panel.w, panel.h, 4.0 * px, y.round()));
    }

    pub fn update(&mut self, dt: f32) {
        self.ui_frames += 1;
        self.clock += dt as f64 * 1000.0;
        // the album over and the player gone, the screen comes back on
        if self.screen_off && !matches!(self.phase, Phase::Music(_)) {
            self.set_screen_off(false);
        }
        self.step_tracker(dt);
        self.tick_shelf_buzz();
        self.step_guide();
        self.step_boot_fade(dt);
        self.step_opening(dt);
        self.step_start_notice(dt);
        // a letter jumped to shows in the pill for a while, then the system comes back
        if self.pill_letter.is_some()
            && self
                .shelf_named
                .is_some_and(|at| self.now().saturating_sub(at) > LETTER_SHOWN_MS)
        {
            self.pill_letter = None;
            self.shelf_platform = cartridge_ui::Printed::default();
            self.name_pending = true;
        }
        // the pill rises with the shelf's system once the shelf can be seen
        if self.name_pending
            && self.shelf_platform.face.is_some()
            && !self.opening_covers()
            && !self.start_notice_hides_shelf()
        {
            self.name_pending = false;
            self.shelf_named = Some(self.now());
        }
        self.timers();
        self.poll_link();
        let now = self.now();
        let ready = self.core_faces_ready();
        if let Some(picker) = &mut self.core_picker {
            if picker.waiting() && (ready || picker.waited(now) >= FACES_WAIT_MS) {
                picker.start(now);
            }
        }
        if self.core_picker.is_some_and(|p| p.finished(now)) {
            self.core_picker = None;
            self.card = None;
        }
        if !self.on_shelf() {
            self.shelf_mut().release_hold();
        }
        // the shelf keeps swaying while it slides away or back
        if self.shelf_shown() {
            let picking = self.core_picker.is_some();
            let shelf = self.shelf_mut();
            shelf.tick(now);
            shelf.hold_still(picking);
            shelf.update(dt);
        }
        if self.slide.as_ref().is_some_and(|s| s.over(now)) {
            self.slide = None;
        }
        if self.power_slide.is_some_and(|s| s.over(now)) {
            self.power_slide = None;
        }
        if matches!(self.phase, Phase::Pictures(_)) {
            self.watch_picture();
        }
        let mut touched = false;
        let next = match &mut self.phase {
            Phase::Inserting {
                cart,
                t,
                core_ready,
                resumed,
                ..
            } => {
                let was = *t;
                *t += dt;
                if !*resumed && was < SEATED_AT && *t >= SEATED_AT {
                    self.buzz = Some(THUMP_MS);
                }
                let at = SEATED_AT - Sfx::Insert.lead();
                touched = !*resumed && was < at && *t >= at;
                (*t >= INSERT_S && *core_ready).then(|| Phase::Playing {
                    cart: std::mem::take(cart),
                })
            }
            Phase::Ejecting { t, .. } => {
                if self.screen <= 0.0 {
                    let was = *t;
                    *t += dt;
                    touched = was < 0.0 && *t >= 0.0;
                }
                (*t >= EJECT_S).then_some(Phase::Shelf)
            }
            _ => None,
        };
        if touched && matches!(self.phase, Phase::Ejecting { .. }) {
            self.buzz = Some(THUMP_MS);
        }
        if touched {
            self.sfx = Some(match self.phase {
                Phase::Ejecting { .. } => Sfx::Eject,
                _ => Sfx::Insert,
            });
        }
        if let Some(phase) = next {
            self.phase = phase;
            self.refused_from = None;
            let seated = match &self.phase {
                Phase::Playing { cart } => Some(cart.clone()),
                _ => None,
            };
            if seated.is_none() {
                self.link_loaded = None;
            }
            self.record_cart(seated);
        }
        self.step_screen(dt);
    }

    fn step_screen(&mut self, dt: f32) {
        let lit = matches!(
            self.phase,
            Phase::Playing { .. }
                | Phase::Polaroids { .. }
                | Phase::Video(_)
                | Phase::Pictures(_)
                | Phase::Music(_)
        );
        let step = if lit {
            dt / POWER_ON_S
        } else {
            -dt / POWER_OFF_S
        };
        self.screen = (self.screen + step).clamp(0.0, 1.0);
    }

    pub fn screen_power(&self) -> f32 {
        self.screen
    }

    pub fn set_game_ready(&mut self, ready: bool) {
        self.game_ready = ready;
    }

    pub fn game_visible(&self) -> bool {
        self.game_ready && self.screen > 0.0
    }

    pub fn tick_ms(&mut self, now: Millis) {
        self.clock = self.clock.max(now as f64);
        self.timers();
    }

    fn timers(&mut self) {
        let (now, watch) = (self.now(), self.wifi_watch());
        self.wifi.tick(now, watch);
        self.bluetooth.tick(now, self.bluetooth_watch());
        self.ssh.tick(now, self.state.ssh);
        self.labels.tick();
        self.take_labels();
        self.play_hold();
        self.note_browsed();
        if self.idle_expired() {
            self.doze();
            self.dozed_idle = !self.lid_closed;
        }
        // the player was left with the lid shut: the sleep it put off comes now
        if self.lid_closed
            && self.power.is_some()
            && !matches!(self.phase, Phase::Doze { .. })
            && !self.plays_on_with_the_lid_shut()
        {
            self.doze();
        }
        if self.doze_expired() {
            self.on_doze_timeout();
        }
        if self.now() >= self.autosave_at.min(self.state_autosave_at) {
            self.autosave();
        }
        self.tick_music();
        self.tick_video();
        self.tick_reader();
        if !self.shutting_down() && self.hotplug.poll(self.now()) {
            self.restart_for_cable();
        }
        if self.now() >= self.battery_at {
            self.battery_at = self.now() + BATTERY_POLL_MS;
            self.battery = self.power.as_ref().and_then(|p| p.battery());
            self.look_at_the_card();
            if let Some(b) = self.battery {
                self.on_battery(b);
            }
        }
        if self.now() >= self.headphones_at {
            self.headphones_at = self.now() + HEADPHONES_POLL_MS;
            let on = self.power.as_ref().is_some_and(|p| p.headphones());
            let outside = route_is_external(&read_route());
            if on != self.headphones || outside != self.external {
                self.headphones = on;
                self.set_external(outside);
                let now = self.now();
                self.hud
                    .show(HudKind::Volume, self.output_volume(), self.muted(), now);
            }
        }
        if self.now() >= self.charge_at {
            self.charge_at = self.now() + CHARGE_POLL_MS;
            if let (Some(power), Some(b)) = (self.power.as_ref(), self.battery.as_mut()) {
                b.charge = power.charge();
            }
            let state = self.led_state();
            self.set_led(state);
        }
        if let Some(GameMenu::Linked {
            since,
            opened: false,
            ..
        }) = self.game_menu
        {
            if self.now().saturating_sub(since) >= LINKED_HOLD_MS {
                self.game_menu = None;
            }
        }
        if let Some(GameMenu::Unplug { since, .. }) = self.game_menu {
            if self.now().saturating_sub(since) >= UNPLUG_HOLD_MS {
                self.game_menu = None;
            }
        }
        if let Some(at) = self.link.as_ref().and_then(|s| s.lost_at) {
            if self.now().saturating_sub(at) >= LINK_LOST_MS {
                self.end_link();
            }
        }
    }

    pub fn led_state(&self) -> LedState {
        let Some(b) = self.battery else {
            return LedState::Running;
        };
        match b.charge {
            Charge::Charging => LedState::Charging,
            Charge::Full => LedState::Charged,
            _ if b.percent <= BATTERY_LOW => LedState::Low,
            _ => LedState::Running,
        }
    }

    fn set_led(&mut self, state: LedState) {
        if self.shutting_down() && state != LedState::Off {
            return;
        }
        if self.last_led == Some(state) {
            return;
        }
        self.last_led = Some(state);
        if let Some(power) = self.power.as_mut() {
            power.set_led(state);
        }
    }

    /// What the handheld does, for the battery log, and the game being played, for its time.
    fn step_tracker(&mut self, dt: f32) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let cart = self.seated_cart().map(|c| (c.platform, c.stem.clone()));
        let (activity, game) = match (&self.phase, cart) {
            (Phase::Playing { .. }, Some((platform, stem))) => (
                format!("game {}", platform.dir_name()),
                Some((
                    cartridge_store::playtime::game_key(platform.dir_name(), &stem),
                    !self.game_menu_open(),
                )),
            ),
            (Phase::Doze { cart: Some(_) }, Some((platform, stem))) => (
                "sleep".to_string(),
                Some((
                    cartridge_store::playtime::game_key(platform.dir_name(), &stem),
                    false,
                )),
            ),
            (Phase::Doze { .. }, _) => ("sleep".to_string(), None),
            (Phase::Music(_), _) => ("music".to_string(), None),
            (Phase::Video(_), _) => ("video".to_string(), None),
            (Phase::Pictures(_), _) => ("pictures".to_string(), None),
            (Phase::Reader, _) => ("books".to_string(), None),
            _ => ("shelf".to_string(), None),
        };
        self.tracker.step(&root, &activity, game, dt);
    }

    fn record_cart(&mut self, cart: Option<String>) {
        let platform = self.seated_cart().map(|c| c.platform);
        if self.state.cart == cart && self.state.cart_platform == platform {
            return;
        }
        self.state.cart = cart;
        self.state.cart_platform = platform;
        self.persist();
    }

    pub(crate) fn persist(&self) {
        let Some(root) = &self.root else {
            return;
        };
        if let Err(e) = write_app_state(root, &self.state) {
            eprintln!("cartridge: cartridge.state: {e}");
        }
    }

    pub fn on_core_ready(&mut self) {
        let Phase::Inserting {
            cart, core_ready, ..
        } = &mut self.phase
        else {
            return;
        };
        *core_ready = true;
        let cart = cart.clone();
        self.retire_refused_resume(&cart);
    }

    fn retire_refused_resume(&mut self, stem: &str) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        if snapshot.resume_trusted() {
            return;
        }
        if !self.named_core {
            return;
        }
        let Some(root) = &self.root else {
            return;
        };
        if let Some(h) = self.pending_save.take() {
            let _ = h.join();
        }
        let ring = StateRing::new(root, self.platform, self.core, stem);
        match ring.retire_resume(&format_stamp(self.wall_secs())) {
            Ok(Some(to)) => eprintln!(
                "cartridge: resume: {} refused this state, moved it to {}",
                self.core.as_str(),
                to.display()
            ),
            Ok(None) => {}
            Err(e) => eprintln!("cartridge: resume: could not move the refused state aside: {e}"),
        }
    }

    pub fn on_core_failed(&mut self) {
        let caught = self.seat();
        let Phase::Inserting { cart, .. } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        self.refuse_out(cart, caught);
        self.hud
            .toast(cartridge_ui::Toast::CouldNotOpen, self.now());
    }

    fn refuse_out(&mut self, cart: String, caught: f32) {
        let t = (1.0 - caught) * EJECT_S;
        self.phase = Phase::Ejecting { cart, t };
        self.refused_from = Some(t);
    }

    pub fn refuse(&mut self) {
        self.refusal = Some(Refusal::started(self.now()));
    }

    pub fn refusal_active(&self, now: Millis) -> bool {
        self.refusal.is_some_and(|r| r.active(now))
    }

    pub fn seat(&self) -> f32 {
        match &self.phase {
            Phase::Shelf => 0.0,
            Phase::Inserting { t, resumed, .. } => {
                if *resumed {
                    1.0
                } else {
                    (t / SEATED_AT).clamp(0.0, 1.0)
                }
            }
            Phase::Ejecting { t, .. } => 1.0 - (t / EJECT_S).clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    pub fn draw(&self, out: &mut Vec<Draw>) {
        // a dark screen is drawn dark: nothing to light that no one sees
        if self.screen_off {
            return out.push(Draw::Rect {
                x: 0.0,
                y: 0.0,
                w: out_w() as f32,
                h: out_h() as f32,
                colour: [0.0, 0.0, 0.0, 1.0],
            });
        }
        // nothing under the opening's black, or the start notice's, need be drawn
        if self.opening_covers() || self.start_notice_covers() {
            self.draw_opening(out);
            self.draw_start_notice(out);
            return self.draw_boot_logo(out);
        }
        // the power screens stand over whatever POWER was held on
        if self.power_shown() {
            return self.draw_power(out);
        }
        // the backdrop never moves: the screens slide over it
        if backdrop_under(&self.phase) {
            self.draw_background(out);
        }
        match &self.slide {
            Some(slide) => {
                let (p, w) = (slide.progress(self.now()), out_w() as f32);
                self.draw_screen(&slide.from, offsets(slide.dir, End::Leaving, p, w), out);
                self.draw_screen(&self.phase, offsets(slide.dir, End::Arriving, p, w), out);
            }
            None => self.draw_screen(&self.phase, Offsets::NONE, out),
        }
        self.draw_bar(out);
        if matches!(
            self.phase,
            Phase::SetClock { .. } | Phase::About | Phase::Doze { .. }
        ) {
            return;
        }
        if let Some(picker) = self.core_picker_shown() {
            self.draw_core_picker(&picker, out);
        }
        if matches!(self.phase, Phase::Shelf) {
            self.draw_shell_screen(out);
        }
        if let Some(menu) = self.game_menu {
            self.draw_game_menu(menu, out);
        }
        if let Some(screen) = &self.disc_screen {
            self.draw_disc_screen(screen, out);
        }
        self.draw_core_options(out);
        self.draw_guide(out);
        self.hud.draw_at(self.now(), self.top_bar_reach(), out);
        self.draw_opening(out);
        self.draw_start_notice(out);
        self.draw_boot_logo(out);
    }

    /// How far down the screen the bar across the top reaches right now: all of it on the
    /// screens that show it, none on the rest, and what is left of it while it slides away or
    /// back with the shelf.
    fn top_bar_reach(&self) -> f32 {
        let shows = |phase: &Phase| match phase {
            Phase::Shelf | Phase::Ejecting { .. } | Phase::Polaroids { .. } => true,
            Phase::Inserting { resumed, .. } => !resumed,
            _ => false,
        };
        let reach = |phase: &Phase, off: Offsets| match shows(phase) {
            true => (TOP_BAR_H + off.bar_dy).max(0.0),
            false => 0.0,
        };
        match &self.slide {
            Some(slide) => {
                let (p, w) = (slide.progress(self.now()), out_w() as f32);
                let from = reach(&slide.from, offsets(slide.dir, End::Leaving, p, w));
                let to = reach(&self.phase, offsets(slide.dir, End::Arriving, p, w));
                from.max(to)
            }
            None => reach(&self.phase, Offsets::NONE),
        }
    }

    /// Draws `phase`, a screen of a slide or the one shown, moved by `off`. A menu screen
    /// moves as one; the shelf moves its carts and its top bar each their own way.
    pub(crate) fn draw_screen(&self, phase: &Phase, off: Offsets, out: &mut Vec<Draw>) {
        let start = out.len();
        match phase {
            Phase::Shelf => return self.draw_shelf(off, out),
            // the lone panels stand over the backdrop, with nothing between
            Phase::SetClock { .. } => self.draw_clock(out),
            // the modal stands over the backdrop, which shows round it
            Phase::Settings { row } => self.draw_settings(*row, out),
            Phase::Background(_) => self.draw_background_screen(out),
            Phase::Equalizer(_) => self.draw_equalizer_screen(out),
            Phase::Sleep(_) => self.draw_sleep_screen(out),
            Phase::System(_) => self.draw_system_screen(out),
            Phase::Music(_) => self.draw_music_screen(out),
            Phase::Video(_) => self.draw_video_screen(out),
            Phase::Pictures(_) => self.draw_viewer_screen(out),
            Phase::Reader => self.draw_reader(out),
            Phase::Labels(_) if typing_of(phase).is_none() => self.draw_labels(out),
            Phase::Cheevos(_) if typing_of(phase).is_none() => self.draw_cheevos(out),
            // the modal and its panels stand over the backdrop, with nothing between
            Phase::Network(screen) if screen.typing.is_none() => self.draw_network(out),
            // the keyboard's modal stands on the backdrop itself
            Phase::Network(_) | Phase::Labels(_) | Phase::Cheevos(_) => {
                if let Some(t) = typing_of(phase) {
                    self.draw_keyboard(&t, out);
                }
            }
            Phase::Bluetooth(_) => self.draw_bluetooth(out),
            Phase::Info(_) => self.draw_info(out),
            Phase::About => self.draw_about(out),
            Phase::App(_) => self.draw_app(out),
            Phase::Inserting { cart, resumed, .. } => {
                if !resumed {
                    self.shelf()
                        .draw_row(Some(cart), 0.0, self.seat(), 1.0, out);
                    self.draw_top_bar(out);
                }
                self.dive(cart, self.seat(), out);
            }
            Phase::Ejecting { cart, .. } => {
                self.shelf()
                    .draw_row(Some(cart), 0.0, self.seat(), 1.0, out);
                self.draw_top_bar(out);
                self.dive(cart, self.seat(), out);
            }
            Phase::Playing { cart } if self.screen < 1.0 => self.dive(cart, 0.0, out),
            Phase::Playing { .. } => self.push_game(out),
            // the save states over the game, under the shelf's top bar; the bar along the bottom
            // is drawn after every screen
            Phase::Polaroids { .. } => {
                self.push_game(out);
                if let Some(p) = &self.polaroids {
                    p.draw(out);
                }
                self.draw_top_bar(out);
            }
            Phase::Doze { .. } => out.push(Draw::Rect {
                x: 0.0,
                y: 0.0,
                w: out_w() as f32,
                h: out_h() as f32,
                colour: [0.0, 0.0, 0.0, 1.0],
            }),
        }
        for d in &mut out[start..] {
            *d = d.shifted(off.dx, off.dy);
        }
    }

    pub fn screen_shake(&self) -> f32 {
        self.shake_at(self.now())
    }

    pub fn shake_at(&self, now: Millis) -> f32 {
        self.shake_when(matches!(self.phase, Phase::Playing { .. }), now)
    }

    pub fn shelf_shake(&self) -> f32 {
        self.shake_when(self.on_shelf() && self.core_picker.is_none(), self.now())
    }

    fn shake_when(&self, mine: bool, now: Millis) -> f32 {
        if !mine {
            return 0.0;
        }
        self.refusal.map_or(0.0, |r| r.offset(now))
    }

    fn push_game(&self, out: &mut Vec<Draw>) {
        if self.game_visible() {
            out.push(Draw::Game);
        }
    }

    /// The cart `stem` on its way into the handheld or out of it, the screen behind it `dim`.
    fn dive(&self, stem: &str, dim: f32, out: &mut Vec<Draw>) {
        let Some((cart, face)) = self.shelf().find(stem) else {
            return;
        };
        let alpha = self.alert_alpha();
        let (rest, scale) = self.shelf().selected_at();
        CartDive {
            cart,
            face,
            mesh: self.shelf().mesh_for(stem),
            stack: self.shelf().stack_for(stem),
            rest,
            scale,
            pose: self.shelf().pose(),
            seat: self.seat(),
            alert: self.alert_face.filter(|_| alpha > 0.0).map(|t| (t, alpha)),
            dim,
            screen: self.screen,
            game: self.game_ready,
        }
        .draw(out);
    }

    pub fn alert_visible(&self) -> bool {
        self.alert_alpha() > 0.0
    }

    /// How much of the refused cart's alert shows: all of it until the cart is `ALERT_HOLD` of
    /// the way out, then fading in the kit's four steps until it is gone at `ALERT_GONE`.
    pub fn alert_alpha(&self) -> f32 {
        let (Some(from), Phase::Ejecting { t, .. }) = (self.refused_from, &self.phase) else {
            return 0.0;
        };
        let span = EJECT_S - from;
        if span <= 0.0 {
            return 0.0;
        }
        let u = ((t - from) / span).clamp(0.0, 1.0);
        stepped((ALERT_GONE - u) / (ALERT_GONE - ALERT_HOLD))
    }

    pub fn set_alert_face(&mut self, face: TexId) {
        self.alert_face = Some(face);
    }

    pub fn set_core_board_faces(&mut self, board: TexId, lid: TexId) {
        self.core_board_face = Some(board);
        self.core_lid_face = Some(lid);
        self.core_faces_stem = self.selected_cart().map(crate::face_builder::faces_key);
    }

    /// The core picker's parts: each core's socket and named chip, indexed by `Core::index`; the
    /// blank chip in the air and its shadow, both sized for the GBA board's sockets; and the
    /// lid's shadow.
    pub fn set_core_part_faces(
        &mut self,
        sockets: Vec<TexId>,
        chips: Vec<TexId>,
        blank: TexId,
        [chip_shadow, lid_shadow]: [TexId; 2],
    ) {
        self.core_socket_faces = sockets;
        self.core_chip_faces = chips;
        self.core_blank_chip_face = Some(blank);
        self.core_chip_shadow_face = Some(chip_shadow);
        self.core_lid_shadow_face = Some(lid_shadow);
    }

    /// The blank chip in the air and its shadow for a board whose sockets are not the GBA's,
    /// such as the SNES's, each sized for them.
    pub fn set_chip_faces_for(&mut self, sockets: Sockets, blank: TexId, shadow: TexId) {
        self.core_chip_faces_for
            .retain(|(fits, _, _)| *fits != sockets);
        self.core_chip_faces_for.push((sockets, blank, shadow));
    }

    /// The blank chip and its shadow that fit `sockets`.
    fn chip_faces_for(&self, sockets: Sockets) -> (Option<TexId>, Option<TexId>) {
        if sockets == GBA_SOCKETS {
            return (self.core_blank_chip_face, self.core_chip_shadow_face);
        }
        self.core_chip_faces_for
            .iter()
            .find(|(fits, _, _)| *fits == sockets)
            .map_or((None, None), |(_, blank, shadow)| {
                (Some(*blank), Some(*shadow))
            })
    }

    pub(crate) fn core_picker_shown(&self) -> Option<CorePicker> {
        self.core_picker.filter(|p| !p.waiting())
    }

    /// The model the cart the shelf is on stands as.
    fn selected_model(&self) -> CartModel {
        self.shelf()
            .model_at(self.shelf().index)
            .unwrap_or(CartModel::Gba)
    }

    fn draw_core_picker(&self, picker: &CorePicker, out: &mut Vec<Draw>) {
        let now = self.now();
        let progress = picker.openness(now);
        let lift = lift_of(progress);
        let (rest, scale) = self.shelf().selected_at();
        // The cart leaves the shelf held the way it was swaying there, and squares up as it
        // opens.
        let pose = self.shelf().pose().toward_rest(lift);
        let model = self.selected_model();
        let shelf = model_cart_at(model, rest, scale);
        let shelf = Placed {
            y: shelf.y - pose.lift,
            ..shelf
        };
        let board = board_from(shelf, progress);
        let zoom = board_zoom(board);
        let ready = self.core_faces_ready();
        let cores = picker.cores();
        let sockets = sockets_of(cores[0]);

        if ready {
            if let Some(tex) = self.core_board_face {
                out.push(posed_face(
                    (board.x, board.y, board.w, board.h),
                    tex,
                    1.0,
                    0.0,
                    pose.yaw,
                ));
            }
            // the parts are pixel art like the board, a texel to `px` screen pixels as it is
            // drawn, each put down on whole art pixels
            let px = SPRITE_PX as f32 * zoom;
            for (core, u) in cores.iter().zip(sockets.u) {
                let Some(tex) = self.core_socket_faces.get(core.index()).copied() else {
                    continue;
                };
                let (x, y) = on_board(board, u, sockets.v);
                out.push(Draw::Tex {
                    x: even(x),
                    y: even(y),
                    w: sockets.w as f32 * px,
                    h: sockets.h as f32 * px,
                    tex,
                    alpha: 1.0,
                });
            }

            // the chip crosses and hops a whole art pixel at a time, level: a turned face
            // would leave the grid
            let chip = picker.chip(now);
            let (first, second) = (sockets.chip_u(0), sockets.chip_u(1));
            let u = (first + (second - first) * chip.across).round();
            let hop = (HOP_LIFT * chip.lift).round();
            let (blank, shadow) = self.chip_faces_for(sockets);
            if hop > 0.0 {
                if let Some(tex) = shadow {
                    let (x, y) = on_board(board, u + SHADOW_AT[0], sockets.chip_v() + SHADOW_AT[1]);
                    out.push(Draw::Tex {
                        x: even(x),
                        y: even(y),
                        w: sockets.shadow_w() as f32 * px,
                        h: SHADOW_H as f32 * px,
                        tex,
                        alpha: stepped(chip.lift * lift),
                    });
                }
            }
            let face = match chip.seated {
                Some(core) => self.core_chip_faces.get(core.index()).copied(),
                None => blank,
            };
            if let Some(tex) = face {
                let (x, y) = on_board(board, u, sockets.chip_v() - hop);
                out.push(Draw::Tex {
                    x: even(x + chip.shake),
                    y: even(y),
                    w: sockets.chip_w as f32 * px,
                    h: sockets.chip_h as f32 * px,
                    tex,
                    alpha: 1.0,
                });
            }
            // the system's settings under the board, coming with it as the cart opens
            if let Some(panel) = self.card_panel.filter(|_| self.card.is_some()) {
                let (w, h) = (panel.w as f32 * px, panel.h as f32 * px);
                out.push(Draw::Tex {
                    x: even(board.x + (board.w - w) / 2.0),
                    y: even(board.y + board.h + CARD_GAP * px),
                    w,
                    h,
                    tex: panel.tex,
                    alpha: stepped(lift),
                });
            }
        }

        // the lid's shadow, a dithered block at the size it rests at, fading in steps as it lifts
        if let Some(tex) = self.core_lid_shadow_face {
            let (lid, _) = lid_of(model, shelf, progress);
            let (w, h) = (
                (LID_SHADOW_W * SPRITE_PX) as f32,
                (LID_SHADOW_H * SPRITE_PX) as f32,
            );
            out.push(Draw::Tex {
                x: even(lid.x + (lid.w - w) / 2.0),
                y: even(lid.y + lid.h + LID_SHADOW_DROP - h / 2.0),
                w,
                h,
                tex,
                alpha: stepped(lift),
            });
        }

        let meshed = self.selected_stem().and_then(|stem| {
            let (_, face) = self.shelf().find(stem)?;
            face.zip(self.shelf().mesh_for(stem))
        });
        let (lid, turn) = lid_of(model, shelf, progress);
        if let Some((tex, mesh)) = meshed {
            // the lid is the cart itself, sides and all, in the model the shelf drew it with
            out.push(posed_cart(
                (lid.x, lid.y, lid.w, lid.h),
                mesh,
                tex,
                [1.0; 4],
                turn,
                pose.yaw,
            ));
        } else if ready {
            if let Some(tex) = self.core_lid_face {
                // the lid's face is padded `TURN_PAD` texels each side, so it can turn unclipped
                let face_w = model_box(model).0 as f32;
                let at = grown(lid, TURN_PAD as f32 * lid.w / face_w);
                push_lid(out, (at.x, at.y, at.w, at.h), tex, turn, pose.yaw);
            }
        } else if let Some((_, Some(tex))) = self
            .selected_stem()
            .and_then(|stem| self.shelf().find(stem))
        {
            push_lid(out, (lid.x, lid.y, lid.w, lid.h), tex, turn, pose.yaw);
        }
    }

    fn auto_link(&self, stem: &str) -> Option<(&Cart, LinkKind)> {
        let cart = self.shelf().carts.iter().find(|c| c.stem == stem)?;
        let auto = link_kind(
            &cart.code,
            &cart.title,
            cartridge_store::header_clean(&cart.rom),
        );
        Some((cart, auto))
    }

    /// The system of the shelf in front.
    pub(crate) fn shelf_platform(&self) -> Option<cartridge_store::Platform> {
        self.shelves.get(self.shelf_at).map(|(p, _)| *p)
    }

    /// A program of its own to hand the screen over to, and the file it runs on: asked for by an
    /// app's diskette.
    pub fn handed_over(&self) -> Option<(&'static str, &std::path::Path)> {
        self.hand_over_to.as_ref().map(|(p, f)| (*p, f.as_path()))
    }

    /// Hands the screen over to `program`, if it is on the card; else says it could not open.
    pub(crate) fn hand_over(&mut self, program: &'static str, file: &std::path::Path) {
        if file.is_file() {
            self.hand_over_to = Some((program, file.to_path_buf()));
        } else {
            self.hud
                .toast(cartridge_ui::Toast::CouldNotOpen, self.now());
        }
    }

    fn on_shelf(&self) -> bool {
        matches!(self.phase, Phase::Shelf)
    }

    /// The shelf is on the screen: shown, or sliding away or back.
    fn shelf_shown(&self) -> bool {
        self.on_shelf()
            || self
                .slide
                .as_ref()
                .is_some_and(|s| matches!(s.from, Phase::Shelf))
    }

    fn insert(&mut self, clean: bool) {
        // no game starts under the start notice
        if !self.on_shelf() || self.start_notice_shown() {
            return;
        }
        if self.on_media_shelf() {
            self.play_held = None;
            return self.open_tape(clean);
        }
        if self.shelf_platform() == Some(cartridge_store::Platform::Apps) {
            self.play_held = None;
            return self.open_app();
        }
        let Some(cart) = self
            .shelf()
            .carts
            .get(self.shelf().index)
            .map(|c| c.stem.clone())
        else {
            return;
        };
        self.play_held = None;
        self.refusal = None;
        self.refused_from = None;
        // a game goes in with its first disc in the drive
        self.disc_in = None;
        self.disc_swap = None;
        self.phase = Phase::Inserting {
            cart,
            t: 0.0,
            core_ready: false,
            resumed: false,
            clean,
        };
    }

    pub fn starting_clean(&self) -> bool {
        matches!(self.phase, Phase::Inserting { clean: true, .. })
    }

    fn play_hold(&mut self) {
        let Some(at) = self.play_held else {
            return;
        };
        if !self.on_shelf() {
            self.play_held = None;
            return;
        }
        if self.now().saturating_sub(at) >= PLAY_HOLD_MS {
            self.insert(true);
        }
    }

    pub(crate) fn eject(&mut self) {
        if self.single_cart() {
            return self.refuse();
        }
        let cart = match &mut self.phase {
            Phase::Playing { cart } | Phase::Inserting { cart, .. } => std::mem::take(cart),
            _ => return,
        };
        self.end_link();
        self.close_game_menu();
        self.flush_eject(&cart);
        self.refusal = None;
        self.refused_from = None;
        self.phase = Phase::Ejecting {
            cart,
            t: -EJECT_HOLD_S,
        };
    }

    fn flush_eject(&mut self, stem: &str) {
        self.settle_saves();
        let (Some(root), Some(snapshot)) = (&self.root, &self.snapshot) else {
            return;
        };
        let Some(state) = snapshot.state() else {
            eprintln!("cartridge: eject: the core gave up no state");
            return;
        };
        let (state, sav) = trusted_write(snapshot.as_ref(), state, "eject");
        match persist::eject(
            root,
            self.platform,
            self.core,
            stem,
            state.as_deref(),
            sav.as_deref(),
        ) {
            Ok(()) => {
                self.state.cart = None;
                self.state.cart_platform = None;
            }
            Err(e) => eprintln!("cartridge: eject: {e}"),
        }
    }

    /// Puts away what plays, its place kept: a video or a tape, when the handheld goes to sleep.
    fn stop_media(&mut self) {
        self.save_video_place();
        self.video = None;
        self.save_music_place();
        self.music = None;
        self.save_picture_place();
        self.picture_loader = None;
        self.save_reader_place();
        self.reader = None;
    }

    /// The music player is open: shutting the lid does not put the handheld to sleep, so that
    /// the music goes on in a pocket. The lid is noted as shut, and the handheld sleeps once the
    /// player is left with the lid still shut (see `timers`). The quiet that sleeps by itself
    /// never counts while a player is open (see `idle_expired`).
    fn plays_on_with_the_lid_shut(&self) -> bool {
        matches!(self.phase, Phase::Music(_))
    }

    fn doze(&mut self) {
        self.dozed_idle = false;
        self.flush_browsed();
        if self.link_active() {
            self.end_link();
        }
        self.close_game_menu();
        self.core_picker = None;
        self.card = None;
        self.slide = None;
        if matches!(self.phase, Phase::Doze { .. }) {
            return;
        }
        self.stop_media();
        self.flush_resume();
        let cart = match &mut self.phase {
            Phase::Playing { cart } | Phase::Polaroids { cart } => Some(std::mem::take(cart)),
            _ => None,
        };
        self.polaroids = None;
        self.phase = Phase::Doze { cart };
        self.dozed_at = self.now();
        self.radio.ask(RadioJob::Cool);
        self.darken_sticks();
        if let Some(power) = &mut self.power {
            power.on_close();
        }
    }

    fn wake(&mut self) {
        let Phase::Doze { cart } = &mut self.phase else {
            return;
        };
        self.dozed_idle = false;
        self.last_input_at = self.clock as Millis;
        self.phase = match cart.take() {
            Some(cart) => Phase::Playing { cart },
            None => Phase::Shelf,
        };
        let refresh_lost = self.power.as_mut().is_some_and(|power| {
            power.on_open();
            power.supports_high_refresh() && !power.high_refresh_enabled()
        });
        if self.state.high_refresh && refresh_lost {
            self.state.high_refresh = false;
            self.persist();
        }
        self.glow_sticks();
    }

    pub fn on_doze_timeout(&mut self) {
        if !matches!(self.phase, Phase::Doze { .. }) {
            return;
        }
        self.begin_power_off();
    }

    fn power_press(&mut self) {
        if std::mem::take(&mut self.woke_on_press) {
            return;
        }
        // music plays on with the screen dark, as a phone's does
        if matches!(self.phase, Phase::Music(_)) {
            return self.set_screen_off(true);
        }
        match self.phase {
            Phase::Doze { .. } => self.wake(),
            _ => self.doze(),
        }
    }

    /// Darkens the screen with the music playing on, or lights it again.
    fn set_screen_off(&mut self, off: bool) {
        if self.screen_off == off {
            return;
        }
        self.screen_off = off;
        self.screen_off_skip_tap = None;
        self.last_input_at = self.now();
        if let Some(power) = &mut self.power {
            if off {
                power.on_close();
            } else {
                power.on_open();
            }
        }
    }

    /// A key with the screen dark: the volume keys turn the music up and down, double-tapping L1
    /// or R1 skips tracks, opening the lid or tapping POWER lights the screen again (held, POWER
    /// opens the power menu as ever), and the rest do nothing.
    fn screen_off_input(&mut self, action: Action) {
        const SCREEN_OFF_SKIP_TAP_MS: Millis = 400;
        match action {
            Action::VolumeUp | Action::VolumeDown => {
                self.adjust(action);
            }
            Action::GbaDown(b @ (Btn::L1 | Btn::R1)) => {
                let now = self.now();
                let double_tap = self
                    .screen_off_skip_tap
                    .is_some_and(|(prev, at)| prev == b && now.saturating_sub(at) <= SCREEN_OFF_SKIP_TAP_MS);
                if double_tap {
                    self.screen_off_skip_tap = None;
                    self.music_input(action);
                } else {
                    self.screen_off_skip_tap = Some((b, now));
                }
            }
            Action::LidOpen | Action::PowerTap => self.set_screen_off(false),
            Action::PowerHold => {
                self.set_screen_off(false);
                self.open_power_menu();
            }
            _ => {}
        }
    }

    /// Opens the cart the shelf is on, its board with a socket for each core that runs its
    /// system and its system's settings under it, the cursor at `sel` (0 on the board). False
    /// where there is no cart, or its system has no core.
    pub(crate) fn open_core_picker(&mut self, sel: usize) -> bool {
        let Some(root) = self.root.clone() else {
            return false;
        };
        let Some(cart) = self.shelf().carts.get(self.shelf().index) else {
            return false;
        };
        let cores = Core::for_platform(cart.platform);
        if cores.is_empty() {
            return false;
        }
        let platform = cart.platform;
        let seat = cartridge_store::system_core(&root, platform);
        let now = self.now();
        let mut card = crate::system_config::Card::new(platform);
        card.sel = sel.min(card.rows().len());
        self.card = Some(card);
        let mut picker = CorePicker::open(cores, seat, now);
        if self.core_faces_ready() {
            picker.start(now);
        }
        self.core_picker = Some(picker);
        self.shelf_mut().release_hold();
        self.play_held = None;
        true
    }

    fn core_faces_ready(&self) -> bool {
        self.core_faces_stem.is_some()
            && self.core_faces_stem == self.selected_cart().map(crate::face_builder::faces_key)
    }

    fn core_picker_input(&mut self, action: Action) {
        let on_board = self.card.is_none_or(|c| c.on_board());
        let press = match action {
            Action::GbaDown(Btn::B) | Action::SelectTap | Action::QuickMenu => Press::Back,
            Action::GbaDown(Btn::Up | Btn::Down) => return self.card_input(action),
            Action::GbaDown(Btn::Left) | Action::ShelfLeft if on_board => Press::Left,
            Action::GbaDown(Btn::Right) | Action::ShelfRight if on_board => Press::Right,
            Action::GbaDown(Btn::A) if on_board => Press::Keep,
            Action::ShelfLeft => return self.card_input(Action::GbaDown(Btn::Left)),
            Action::ShelfRight => return self.card_input(Action::GbaDown(Btn::Right)),
            _ => return self.card_input(action),
        };
        let now = self.now();
        let Some(picker) = &mut self.core_picker else {
            return;
        };
        let before = picker.seat();
        let outcome = picker.press(press, now);
        let after = picker.seat();
        // the system plays on the core the chip heads for from the moment it sets off
        match outcome {
            Outcome::Write(core) => self.write_core(core),
            _ if after != before => self.write_core(after),
            _ => {}
        }
    }

    fn open_game_menu(&mut self) {
        if self.game_menu.is_some() {
            return;
        }
        if self.link_active() {
            return self.refuse();
        }
        // link play is the GBA's and the Game Boys': a SNES or PlayStation game never starts it
        if !matches!(self.platform, Platform::Gba | Platform::Gb | Platform::Gbc) {
            self.hud.toast(Toast::NoLink, self.now());
            return;
        }
        if self.core == Core::Gambatte {
            self.hud.toast(Toast::NeedsMgba, self.now());
            return;
        }
        if self.core == Core::Mgba {
            let wireless = self
                .seated()
                .is_some_and(|stem| self.link_mode(stem).0 == LinkKind::Wireless);
            if wireless {
                self.hud.toast(Toast::NeedsGpsp, self.now());
                return;
            }
            self.link_hardware = LinkKind::Cable;
            self.radio.ask(RadioJob::Warm);
            self.game_menu = Some(GameMenu::Pick(self.last_role));
            return;
        }
        if self.platform != Platform::Gba {
            self.hud.toast(Toast::NoLink, self.now());
            return;
        }
        let carried = self
            .seated()
            .and_then(|stem| self.auto_link(stem))
            .is_some_and(|(cart, _)| link_carried(&cart.code, &cart.title));
        if !carried {
            self.hud.toast(Toast::NoLink, self.now());
            return;
        }
        if self.core != Core::Gpsp {
            self.hud.toast(Toast::NeedsGpsp, self.now());
            return;
        }
        let hardware = self
            .seated()
            .map_or(LinkKind::Cable, |stem| self.link_mode(stem).0);
        self.link_hardware = hardware;
        self.radio.ask(RadioJob::Warm);
        self.game_menu = Some(GameMenu::Pick(self.last_role));
    }

    /// SELECT + MENU in a game: the DISC screen on a PlayStation game, else the link screen, or
    /// the link under way.
    fn game_menu_shortcut(&mut self) {
        if self.swaps_discs() {
            return self.open_disc_screen();
        }
        // a DS game has no link here: its core's options are there instead
        if self.platform == cartridge_store::Platform::Nds {
            return self.open_core_options();
        }
        let Some(client_id) = self.link_client_id() else {
            return self.open_game_menu();
        };
        let now = self.now();
        self.game_menu = Some(GameMenu::Linked {
            role: LinkRow::from_client_id(client_id),
            worked: now,
            since: now,
            opened: true,
        });
    }

    fn end_link_from_menu(&mut self) {
        let role = self
            .link_client_id()
            .map_or(self.last_role, LinkRow::from_client_id);
        self.end_link();
        self.hud.toast(Toast::LinkEnded, self.now());
        self.unplug(role);
    }

    fn unplug(&mut self, role: LinkRow) {
        self.game_menu = Some(GameMenu::Unplug {
            role,
            since: self.now(),
        });
    }

    pub fn set_radio_jobs(&mut self, jobs: Box<dyn RadioJobs>) {
        self.radio = jobs;
    }

    fn game_menu_input(&mut self, action: Action) {
        let Some(menu) = self.game_menu else {
            return;
        };
        match menu {
            GameMenu::Pick(role) => match action {
                Action::GbaDown(Btn::Left) | Action::GbaDown(Btn::Right) => {
                    self.last_role = role.other();
                    self.game_menu = Some(GameMenu::Pick(role.other()));
                }
                Action::GbaDown(Btn::Select) => self.switch_hardware(),
                Action::GbaDown(Btn::A) => self.pick_link(role),
                Action::GbaDown(Btn::B) | Action::GameMenu => self.close_game_menu(),
                _ => {}
            },
            GameMenu::Working { .. } => {
                if action == Action::GbaDown(Btn::B) {
                    if let Some(starting) = &mut self.starting {
                        starting.starter.cancel();
                    }
                    if let Some(reload) = &mut self.reload {
                        reload.cancelled = true;
                    }
                }
            }
            GameMenu::Linked { opened: true, .. } => match action {
                Action::GbaDown(Btn::A) => self.end_link_from_menu(),
                Action::GbaDown(Btn::B) | Action::GameMenu => self.close_game_menu(),
                _ => {}
            },
            GameMenu::Linked { .. } => {}
            GameMenu::Failed { .. } => {
                if matches!(
                    action,
                    Action::GbaDown(Btn::A) | Action::GbaDown(Btn::B) | Action::GameMenu
                ) {
                    self.close_game_menu();
                }
            }
            GameMenu::Unplug { .. } => {}
        }
    }

    pub fn start_link(&mut self, starter: LinkStarter, client_id: u16) {
        self.start_link_from(starter, client_id, self.now());
    }

    fn start_link_from(&mut self, starter: LinkStarter, client_id: u16, since: Millis) {
        if let Some(mut old) = self.starting.replace(LinkStarting { starter, client_id }) {
            old.starter.cancel();
        }
        self.game_menu = Some(GameMenu::Working {
            role: LinkRow::from_client_id(client_id),
            step: LinkStep::Radio,
            since,
        });
    }

    fn switch_hardware(&mut self) {
        let Some(stem) = self.seated().map(str::to_string) else {
            return;
        };
        if !self.link_switchable(&stem) {
            return self.refuse();
        }
        let other = self.link_hardware.other();
        self.link_hardware = other;
        self.link_choices.insert(stem, other);
    }

    pub(crate) fn link_switchable(&self, stem: &str) -> bool {
        self.auto_link(stem).is_some_and(|(cart, auto)| {
            serial_option(self.link_hardware.other(), auto, &cart.code, &cart.title)
                != serial_option(self.link_hardware, auto, &cart.code, &cart.title)
        })
    }

    fn pick_link(&mut self, role: LinkRow) {
        let Some(stem) = self.seated().map(str::to_string) else {
            return;
        };
        let loaded = self.link_loaded.unwrap_or("auto");
        if self.core == Core::Mgba {
            let player = role.client_id() as u8;
            if self.link_player == Some(player) {
                return self.start_link(
                    LinkStarter::spawn(role.role(), link_port()),
                    role.client_id(),
                );
            }
            if self.snapshot.as_ref().is_some_and(|s| !s.resume_trusted()) {
                return self.refuse();
            }
            self.link_player = Some(player);
            self.link_reload = Some((stem.clone(), loaded));
            self.reload = Some(Reload {
                stem,
                role,
                cancelled: false,
                from: self.link_hardware,
                from_serial: loaded,
                fallback: false,
            });
            self.game_menu = Some(GameMenu::Working {
                role,
                step: LinkStep::Radio,
                since: self.now(),
            });
            return;
        }
        let (_, serial) = self.link_mode(&stem);
        if serial == loaded {
            return self.start_link(
                LinkStarter::spawn(role.role(), link_port()),
                role.client_id(),
            );
        }
        if self.snapshot.as_ref().is_some_and(|s| !s.resume_trusted()) {
            return self.refuse();
        }
        self.link_reload = Some((stem.clone(), serial));
        self.reload = Some(Reload {
            stem,
            role,
            cancelled: false,
            from: self.link_hardware.other(),
            from_serial: loaded,
            fallback: false,
        });
        self.game_menu = Some(GameMenu::Working {
            role,
            step: LinkStep::Radio,
            since: self.now(),
        });
    }

    fn refuse_seated(&mut self) {
        self.close_game_menu();
        let caught = self.seat();
        let cart = match &mut self.phase {
            Phase::Playing { cart } => Some(std::mem::take(cart)),
            Phase::Doze { cart } => {
                *cart = None;
                None
            }
            _ => None,
        };
        if let Some(cart) = cart {
            self.refuse_out(cart, caught);
        }
    }

    fn close_game_menu(&mut self) {
        self.game_menu = None;
        self.disc_screen = None;
        self.core_options = None;
        if let Some(mut starting) = self.starting.take() {
            starting.starter.cancel();
        }
        if !self.link_active() {
            self.radio.ask(RadioJob::Cool);
        }
        let uncollected =
            self.link_reload.is_some() && self.reload.as_ref().is_some_and(|r| !r.fallback);
        if uncollected {
            self.link_reload = None;
            self.reload = None;
        } else if let Some(reload) = &mut self.reload {
            reload.cancelled = true;
        }
    }

    fn working_role(&self, client_id: u16) -> (LinkRow, Millis) {
        match self.game_menu {
            Some(GameMenu::Working { role, since, .. }) => (role, since),
            _ => (LinkRow::from_client_id(client_id), self.now()),
        }
    }

    fn poll_link(&mut self) {
        if self.power_screen.is_some() {
            return;
        }
        let Some(mut starting) = self.starting.take() else {
            return;
        };
        match starting.starter.poll() {
            None => self.starting = Some(starting),
            Some(LinkProgress::At(step)) => {
                if let Some(GameMenu::Working { role, since, .. }) = self.game_menu {
                    self.game_menu = Some(GameMenu::Working { role, step, since });
                }
                self.starting = Some(starting);
            }
            Some(LinkProgress::Ready(link)) => {
                let (role, worked) = self.working_role(starting.client_id);
                self.game_menu = Some(GameMenu::Linked {
                    role,
                    worked,
                    since: self.now(),
                    opened: false,
                });
                self.begin_link(starting.client_id);
                self.link_transport = Some((starting.client_id, Box::new(link)));
            }
            Some(LinkProgress::Failed(LinkFail::Cancelled)) => self.game_menu = None,
            Some(LinkProgress::Failed(fail)) => {
                let (role, worked) = self.working_role(starting.client_id);
                self.game_menu = Some(GameMenu::Failed {
                    role,
                    fail,
                    worked,
                    since: self.now(),
                });
            }
        }
    }

    fn write_core(&self, core: Core) {
        let (Some(root), Some(cart)) = (
            self.root.clone(),
            self.shelf().carts.get(self.shelf().index),
        ) else {
            return;
        };
        if let Err(e) = cartridge_store::write_system_core(&root, cart.platform, core) {
            eprintln!("cartridge: core: could not write selected_core.ini: {e}");
        }
    }

    /// Powers off once the screen saying so has slid in, ending a link session first. Once the
    /// handheld is going down, either way, nothing changes that.
    pub(crate) fn begin_power_off(&mut self) {
        if self.shutting_down() {
            return;
        }
        if self.link_active() {
            self.end_link();
        }
        self.close_game_menu();
        self.powering_off = true;
        self.buzz = Some(THUMP_MS);
        self.act_at = self.now() + SHUTDOWN_SHOW_MS;
        self.set_led(LedState::Off);
        self.show_going(PowerChoice::PowerOff);
    }

    /// Restarts once the screen saying so has slid in.
    /// SELECT+START on a read-only card: the repair, once the battery holds enough for it.
    fn begin_repair(&mut self) {
        if !self.card_read_only || self.shutting_down() {
            return;
        }
        let low = self.battery.is_some_and(|b| {
            b.percent < REPAIR_BATTERY_MIN && !matches!(b.charge, Charge::Charging | Charge::Full)
        });
        if low {
            self.hud.toast(Toast::CardRepairLowBattery, self.now());
            return;
        }
        self.close_game_menu();
        self.repairing = true;
        self.act_at = self.now() + SHUTDOWN_SHOW_MS;
        self.set_led(LedState::Off);
        self.show_going(PowerChoice::Restart);
    }

    pub(crate) fn begin_restart(&mut self) {
        if self.shutting_down() {
            return;
        }
        self.close_game_menu();
        self.restarting = true;
        self.act_at = self.now() + SHUTDOWN_SHOW_MS;
        self.set_led(LedState::Off);
        self.show_going(PowerChoice::Restart);
    }

    pub fn on_battery(&mut self, b: Battery) {
        if b.percent > BATTERY_CRITICAL || self.powering_off {
            return;
        }
        if matches!(b.charge, Charge::Charging | Charge::Full) {
            return;
        }
        self.flush_resume();
        self.begin_power_off();
    }

    /// The handheld has been left alone for as long as the settings let it be, where sleeping
    /// does no harm: not asleep, not in a link game, not going down, not fetching labels.
    /// Sets the minutes of quiet before sleep and of sleep before power off, 0 for never.
    pub fn set_sleep(&mut self, idle_min: u8, off_min: u8) {
        self.state.sleep_idle_min = idle_min;
        self.state.sleep_off_min = off_min;
    }

    fn idle_expired(&self) -> bool {
        let min = self.state.sleep_idle_min;
        if min == 0 || self.link_active() || self.shutting_down() || self.labels.working() {
            return false;
        }
        // the music player, playing or paused, keeps the handheld awake as a game does: it
        // dims the screen instead
        if matches!(
            self.phase,
            Phase::Music(_) | Phase::Video(_) | Phase::Pictures(_) | Phase::Reader
        ) {
            return false;
        }
        if matches!(self.phase, Phase::Doze { .. } | Phase::SetClock { .. }) || self.power.is_none()
        {
            return false;
        }
        self.now().saturating_sub(self.last_input_at) >= Millis::from(min) * 60_000
    }

    /// The sleep has lasted as long as the settings let it before the handheld powers off.
    fn doze_expired(&self) -> bool {
        let min = self.state.sleep_off_min;
        if min == 0 || self.link_active() || !matches!(self.phase, Phase::Doze { .. }) {
            return false;
        }
        self.now().saturating_sub(self.dozed_at) >= Millis::from(min) * 60_000
    }

    pub fn settle_saves(&mut self) {
        if let Some(h) = self.pending_save.take() {
            let _ = h.join();
        }
    }

    fn autosave(&mut self) {
        let now = self.now();
        self.autosave_at = now + AUTOSAVE_MS;
        let with_state = now >= self.state_autosave_at;
        if with_state {
            self.state_autosave_at = now + STATE_AUTOSAVE_MS;
        }
        self.settle_saves();
        let (Some(root), Some(snapshot), Some(cart)) = (&self.root, &self.snapshot, self.seated())
        else {
            return;
        };
        let (state, sav) = if with_state {
            let Some(state) = snapshot.state() else {
                eprintln!("cartridge: autosave: the core gave up no state");
                return;
            };
            trusted_write(snapshot.as_ref(), state, "autosave")
        } else {
            let sav = snapshot.save_ram().filter(|_| snapshot.save_ram_trusted());
            (None, sav)
        };
        let (root, platform, core, cart) =
            (root.clone(), self.platform, self.core, cart.to_owned());
        let write = move || {
            if let Err(e) = persist::flush(
                &root,
                platform,
                core,
                &cart,
                state.as_deref(),
                sav.as_deref(),
            ) {
                eprintln!("cartridge: autosave: {e}");
            }
        };
        match std::thread::Builder::new()
            .name("cartridge-autosave".into())
            .spawn(write)
        {
            Ok(h) => self.pending_save = Some(h),
            Err(e) => eprintln!("cartridge: autosave: no writer thread: {e}"),
        }
    }

    pub fn flush_resume(&mut self) {
        self.settle_saves();
        if let Some(root) = self.root.clone() {
            self.tracker.flush(&root);
        }
        self.autosave_at = self.now() + AUTOSAVE_MS;
        self.state_autosave_at = self.now() + STATE_AUTOSAVE_MS;
        let (Some(root), Some(snapshot), Some(cart)) = (&self.root, &self.snapshot, self.seated())
        else {
            return;
        };
        let Some(state) = snapshot.state() else {
            eprintln!("cartridge: flush: the core gave up no state");
            return;
        };
        let (state, sav) = trusted_write(snapshot.as_ref(), state, "flush");
        if let Err(e) = persist::flush(
            root,
            self.platform,
            self.core,
            cart,
            state.as_deref(),
            sav.as_deref(),
        ) {
            eprintln!("cartridge: flush: {e}");
        }
    }

    fn ring(&self) -> Option<StateRing> {
        let (Some(root), Some(cart)) = (&self.root, self.seated()) else {
            return None;
        };
        Some(StateRing::new(root, self.platform, self.core, cart))
    }

    pub(crate) fn seated(&self) -> Option<&str> {
        match &self.phase {
            Phase::Playing { cart } | Phase::Polaroids { cart } => Some(cart),
            _ => None,
        }
    }

    fn entries(&self) -> Vec<StateEntry> {
        self.ring().and_then(|r| r.list().ok()).unwrap_or_default()
    }

    pub(crate) fn open_polaroids(&mut self) {
        if self.link_active() {
            return self.refuse();
        }
        let entries = self.entries();
        if entries.is_empty() {
            return self.refuse();
        }
        let Phase::Playing { cart } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        self.polaroids = Some(Polaroids::new(entries));
        self.phase = Phase::Polaroids { cart };
    }

    fn close_polaroids(&mut self) {
        let Phase::Polaroids { cart } = &mut self.phase else {
            return;
        };
        let cart = std::mem::take(cart);
        self.polaroids = None;
        self.phase = Phase::Playing { cart };
    }

    fn load_selected(&mut self) {
        let state = self
            .polaroids
            .as_ref()
            .and_then(|p| p.selected())
            .map(|e| e.state.clone());
        let refused = state.map(|state| self.load_file(&state)) == Some(false);
        if !refused {
            self.close_polaroids();
        }
    }

    pub(crate) fn load_newest(&mut self) {
        let Some(newest) = self.entries().first().map(|e| e.state.clone()) else {
            return self.refuse();
        };
        self.load_file(&newest);
    }

    fn load_file(&mut self, state: &Path) -> bool {
        if !self.may_load_state() {
            self.refuse();
            return false;
        }
        let Some(snapshot) = &self.snapshot else {
            return false;
        };
        let bytes = match std::fs::read(state) {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("cartridge: load: {e}");
                return false;
            }
        };
        snapshot.load(bytes);
        self.hud.toast(Toast::StateLoaded, self.now());
        true
    }

    pub(crate) fn save_state(&mut self) {
        let (Some(ring), Some(snapshot)) = (self.ring(), &self.snapshot) else {
            return;
        };
        if !snapshot.resume_trusted() {
            eprintln!(
                "cartridge: save: the core refused the resume it was given, not pushing a state"
            );
            return self.refuse();
        }
        let Some(state) = snapshot.state() else {
            eprintln!("cartridge: save: the core gave up no state");
            return;
        };
        let thumb = snapshot.thumb().unwrap_or_default();
        let stamp = free_stamp(&ring, self.wall_secs());
        if let Err(e) = ring.push(&state, &thumb, &stamp) {
            eprintln!("cartridge: save: {e}");
            return;
        }
        self.hud.toast(Toast::StateSaved, self.now());
    }

    /// What shows over the screen for a moment or while it lasts: the gauge, the toast and the
    /// badge in the corner.
    pub fn hud(&self) -> &Hud {
        &self.hud
    }

    /// The HUD, for the frontend to hand it the faces it asks for.
    pub fn hud_mut(&mut self) -> &mut Hud {
        &mut self.hud
    }

    pub fn toast(&self) -> Option<Toast> {
        self.hud.said(self.now())
    }

    pub fn polaroid_entries(&self) -> &[StateEntry] {
        match &self.polaroids {
            Some(p) => &p.entries,
            None => &[],
        }
    }

    pub fn set_polaroid_faces(&mut self, faces: Vec<TexId>) {
        if let Some(p) = &mut self.polaroids {
            p.set_faces(faces);
        }
    }

    /// The save-state switcher while it is open.
    pub fn polaroids(&self) -> Option<&Polaroids> {
        self.polaroids.as_ref()
    }

    /// The switcher's SAVE STATES panel, uploaded as `tex`, `w` by `h` art pixels.
    pub fn set_polaroid_panel(&mut self, tex: TexId, w: u32, h: u32) {
        if let Some(p) = &mut self.polaroids {
            p.set_panel_face(tex, w, h);
        }
    }
}

fn trusted_write(
    snapshot: &dyn Snapshot,
    state: Vec<u8>,
    verb: &str,
) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let state = if snapshot.resume_trusted() {
        Some(state)
    } else {
        eprintln!(
            "cartridge: {verb}: the core refused the resume it was given, not overwriting the saved one"
        );
        None
    };
    let sav = snapshot.save_ram();
    let sav = if snapshot.save_ram_trusted() {
        sav
    } else {
        if sav.is_some() {
            eprintln!(
                "cartridge: {verb}: the core refused the save ram it was given, not overwriting the saved one"
            );
        }
        None
    };
    (state, sav)
}

fn up(level: u8, step: u8, max: u8) -> u8 {
    level.saturating_add(step).min(max)
}

/// Whether the backdrop is drawn under `phase`: under the shelf and every menu, and under a
/// cart going in or coming out, but not under a game, nor a cart resumed at boot.
pub(crate) fn backdrop_under(phase: &Phase) -> bool {
    !matches!(
        phase,
        Phase::Playing { .. }
            | Phase::Polaroids { .. }
            | Phase::Doze { .. }
            | Phase::Inserting { resumed: true, .. }
    )
}

fn system_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn free_stamp(ring: &StateRing, now: i64) -> String {
    let taken: Vec<String> = ring
        .list()
        .map(|l| l.into_iter().map(|e| e.stamp).collect())
        .unwrap_or_default();
    let mut secs = now;
    let mut stamp = format_stamp(secs);
    while taken.contains(&stamp) {
        secs += 1;
        stamp = format_stamp(secs);
    }
    stamp
}

impl App {
    /// Whether Five Games is on.
    pub fn focus_on(&self) -> bool {
        self.focus.is_some()
    }

    /// While Five Games' games are being picked: how many are marked.
    pub fn picking_count(&self) -> Option<usize> {
        self.picking.as_ref().map(Vec::len)
    }

    /// Whether the cart the shelf rests on is marked, while games are being picked.
    pub fn selected_picked(&self) -> bool {
        let (Some(picked), Some(cart)) =
            (&self.picking, self.shelf().carts.get(self.shelf().index))
        else {
            return false;
        };
        picked
            .iter()
            .any(|(p, s)| *p == cart.platform && *s == cart.stem)
    }

    /// The faces of the shelves laid out anew, for their textures to be given back.
    pub fn take_dropped_faces(&mut self) -> Vec<TexId> {
        std::mem::take(&mut self.dropped_faces)
    }

    /// Whether the faces must be drawn again, the shelves laid out anew; asking clears it.
    pub fn take_faces_stale(&mut self) -> bool {
        std::mem::take(&mut self.faces_stale)
    }

    /// Lays the shelves out again from every cart: Five Games' one shelf of its games, in the
    /// order they were picked, or a shelf for each system.
    pub(crate) fn lay_out_shelves(&mut self) {
        let focused: Option<Vec<Cart>> = self.focus.as_ref().map(|games| {
            games
                .iter()
                .filter_map(|(p, stem)| {
                    self.all_carts
                        .iter()
                        .find(|c| c.platform == *p && c.stem == *stem)
                        .cloned()
                })
                .collect()
        });
        for (_, shelf) in &mut self.shelves {
            self.dropped_faces.extend(shelf.take_faces());
        }
        self.shelves = match focused {
            Some(carts) if !carts.is_empty() => {
                vec![(carts[0].platform, playful(Shelf::new(carts)))]
            }
            _ => shelves_of(self.all_carts.clone()),
        };
        self.shelf_at = self
            .shelves
            .iter()
            .position(|(_, s)| !s.carts.is_empty())
            .unwrap_or(0);
        self.shelf_platform = cartridge_ui::Printed::default();
        self.pill_letter = None;
        self.faces_stale = true;
        self.fill_all_media();
    }

    /// Starts picking Five Games' games on the shelf, with every system's carts on it and the
    /// games kept now marked, so they can be changed.
    pub(crate) fn begin_picking(&mut self) {
        let kept = self.focus.clone().unwrap_or_default();
        if self.focus.is_some() {
            // every system's shelf is laid out to pick from, Five Games' own kept till START
            let focus = self.focus.take();
            self.lay_out_shelves();
            self.focus = focus;
        }
        self.picking = Some(kept);
        self.go(Phase::Shelf, Dir::FromAside);
    }

    /// While picking: A marks or unmarks the cart the shelf rests on, five at the most; START
    /// keeps those marked, one at the least; B gives up, leaving Five Games as it was.
    pub(crate) fn picking_input(&mut self, action: Action) {
        match action {
            Action::GbaDown(Btn::A) => {
                let Some(cart) = self.shelf().carts.get(self.shelf().index).cloned() else {
                    return;
                };
                let Some(picked) = self.picking.as_mut() else {
                    return;
                };
                let key = (cart.platform, cart.stem.clone());
                if let Some(at) = picked.iter().position(|k| *k == key) {
                    picked.remove(at);
                } else if picked.len() < cartridge_store::FOCUS_MAX {
                    picked.push(key);
                } else {
                    self.hud.toast(Toast::PickAtMost, self.now());
                    return self.refuse();
                }
                self.shelf_platform = cartridge_ui::Printed::default();
            }
            Action::GbaDown(Btn::Start) => {
                let picked = self.picking.take().unwrap_or_default();
                if picked.is_empty() {
                    self.picking = Some(picked);
                    self.hud.toast(Toast::PickAtLeast, self.now());
                    return self.refuse();
                }
                self.set_focus(Some(picked));
            }
            Action::GbaDown(Btn::B) => {
                self.picking = None;
                self.shelf_platform = cartridge_ui::Printed::default();
                if self.focus_on() {
                    self.lay_out_shelves();
                }
            }
            _ => {}
        }
    }

    /// Switches Five Games on with `games`, or off, keeping it so across a restart.
    pub(crate) fn set_focus(&mut self, games: Option<Vec<(Platform, String)>>) {
        if let Some(root) = &self.root {
            if let Err(e) = cartridge_store::write_focus(root, games.as_deref()) {
                eprintln!("cartridge: five games: {e}");
            }
        }
        self.focus = games;
        self.lay_out_shelves();
    }
}

/// A shelf of the launcher's own: its carts do tricks as well as sway.
pub(crate) fn playful(mut shelf: Shelf) -> Shelf {
    shelf.set_playful(true);
    shelf
}

/// Where the sound is going, as `audioroute.sh` last wrote it: `speaker`, `hdmi`, `usb:<card>` or
/// `bluetooth:<address>`; nothing where it has not run.
pub(crate) fn read_route() -> String {
    let run = std::env::var_os("AGS_RUN").unwrap_or_else(|| "/run".into());
    std::fs::read_to_string(std::path::Path::new(&run).join("cartridge-route")).unwrap_or_default()
}

/// Whether a route is something outside the handheld: anything but its own speaker.
pub fn route_is_external(route: &str) -> bool {
    !matches!(route.trim(), "" | "speaker")
}
