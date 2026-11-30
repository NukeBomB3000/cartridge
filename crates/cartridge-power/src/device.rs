use std::ffi::{c_int, c_ulong, c_void};
use std::fs;
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::refresh::PanelRefresh;
use crate::{Battery, Charge, LedState, Platform, RepairResult, BACKLIGHT_STEPS};

const DEV_INPUT: &str = "/dev/input";

const RUN_DIR: &str = "/run";

/// The card repair: its script and the exFAT checker on the card, where they are copied to run
/// from with the card unmounted, and where the script leaves how it went.
const REPAIR_SCRIPT: &str = "repair.sh";
const FSCK_EXFAT: &str = "fsck.exfat";
const REPAIR_STAGE: &str = "/tmp/cartridge-repair";
const REPAIR_RESULT: &str = "/data/cartridge-repair.result";

pub fn uptime_seconds(s: &str) -> Option<String> {
    let first = s.split_whitespace().next()?;
    if !first.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    if !first.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(first.to_string())
}

pub fn record_first_frame(run: &Path, uptime: &str) {
    let marker = run.join("boot-first-frame");
    let again = marker.exists();
    if !again {
        let _ = fs::write(&marker, format!("{uptime}\n"));
    }
    let label = if again {
        "first-frame-again"
    } else {
        "first-frame"
    };
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(run.join("boot-trace"))
    {
        let _ = writeln!(f, "{uptime} {label}");
    }
}

pub fn trace_first_frame() {
    let Ok(raw) = fs::read_to_string("/proc/uptime") else {
        return;
    };
    let Some(up) = uptime_seconds(&raw) else {
        return;
    };
    record_first_frame(Path::new(RUN_DIR), &up);
}

const EV_FF: u16 = 0x15;
const FF_RUMBLE: u16 = 0x50;
const EVIOCSFF: c_ulong = 0x4030_4580;

const DISPDBG_MAX: u32 = 255;

enum Backlight {
    Class(PathBuf),
    Dispdbg(PathBuf),
}

enum Led {
    Multi(PathBuf),
    Mono { dir: PathBuf, max: u32 },
}

pub struct DevicePlatform {
    root: PathBuf,
    sysfs: PathBuf,
    backlight: Option<Backlight>,
    max_brightness: u32,
    curve: BacklightCurve,
    battery: Option<PathBuf>,
    rtc: Option<PathBuf>,
    motor: Option<Drive>,
    led: Option<Led>,
    refresh: Option<PanelRefresh>,
}

impl DevicePlatform {
    /// The handheld cartridge runs on, its model the one BASEOS_TARGET names, else the one
    /// /etc/baseos-release does.
    pub fn new(root: PathBuf) -> Self {
        let target = std::env::var("BASEOS_TARGET")
            .ok()
            .or_else(|| crate::baseos_release().and_then(|r| r.target));
        DevicePlatform::probe(Path::new("/sys"), root, target.as_deref())
    }

    /// The handheld under `sysfs`. Its panel's refresh is only ever driven where `target`, the
    /// BaseOS model, is one whose panel is known, and the device tree says it is that panel.
    pub fn probe(sysfs: &Path, root: PathBuf, target: Option<&str>) -> Self {
        let class = first_dir(&sysfs.join("class/backlight"), |d| {
            d.join("brightness").is_file()
        });
        let max_brightness = class
            .as_ref()
            .and_then(|d| read_number(&d.join("max_brightness")))
            .unwrap_or(DISPDBG_MAX);
        let backlight = match class {
            Some(dir) => Some(Backlight::Class(dir)),
            None => {
                let dbg = sysfs.join("kernel/debug/dispdbg");
                dbg.join("param")
                    .is_file()
                    .then_some(Backlight::Dispdbg(dbg))
            }
        };
        let battery = first_dir(&sysfs.join("class/power_supply"), is_battery);
        let rtc = first_dir(&sysfs.join("class/rtc"), |_| true);
        let motor = Motor::open(sysfs).map(Drive::start);
        let led = first_dir(&sysfs.join("class/leds"), |d| {
            d.join("multi_intensity").is_file() || d.join("brightness").is_file()
        })
        .map(|dir| {
            if dir.join("multi_intensity").is_file() {
                Led::Multi(dir)
            } else {
                let max = read_number(&dir.join("max_brightness")).unwrap_or(255);
                Led::Mono { dir, max }
            }
        });
        DevicePlatform {
            root,
            sysfs: sysfs.to_path_buf(),
            backlight,
            max_brightness,
            curve: BacklightCurve::for_target(target),
            battery,
            rtc,
            motor,
            led,
            refresh: target.and_then(|target| PanelRefresh::probe(sysfs, target)),
        }
    }

    /// The battery tracker's `off` line, so the next boot's line shows what was lost while off.
    fn battery_off_line(&self) {
        use std::io::Write;
        let Some(dir) = self.battery.as_ref() else {
            return;
        };
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();
        let mv = read("voltage_now")
            .trim()
            .parse::<u64>()
            .map_or(String::new(), |uv| (uv / 1000).to_string());
        let activity = fs::read_to_string("/run/cartridge-activity").unwrap_or_default();
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join("Config/battery.csv"))
        {
            let _ = writeln!(
                f,
                "{},off,{},{mv},{},{}",
                self.now(),
                read("capacity").trim(),
                read("status").trim(),
                activity.trim()
            );
            let _ = f.sync_all();
        }
    }

    fn breadcrumb(&self, line: &str) {
        use std::io::Write;
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join("ags-shutdown-trace.log"))
        {
            let _ = writeln!(f, "{} {line}", self.now());
            let _ = f.sync_all();
        }
    }

    pub fn trace_boot(&self) {
        self.breadcrumb("boot: platform up, trace working");
    }

    pub fn report(&self) -> String {
        let leaf = |p: &Path| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string())
        };
        let name = |p: &Option<PathBuf>, absent: &str| match p {
            Some(p) => leaf(p),
            None => absent.to_string(),
        };
        let backlight = match &self.backlight {
            Some(Backlight::Class(dir)) => leaf(dir),
            Some(Backlight::Dispdbg(_)) => "dispdbg".to_string(),
            None => "no backlight".to_string(),
        };
        let motor = match &self.motor {
            Some(m) => format!("motor {}", m.name),
            None => "no motor".to_string(),
        };
        let refresh = match self.refresh {
            Some(_) => "120 Hz panel",
            None => "60 Hz panel",
        };
        format!(
            "backlight {} (0 to {}), battery {}, {}, {motor}, {refresh}",
            backlight,
            self.max_brightness,
            name(&self.battery, "no battery"),
            name(&self.rtc, "no rtc"),
        )
    }
}

fn ran(what: &str, result: std::io::Result<std::process::ExitStatus>) {
    match result {
        Ok(status) if status.success() => eprintln!("cartridge: {what} ok"),
        Ok(status) => eprintln!("cartridge: {what} {status}"),
        Err(e) => eprintln!("cartridge: {what}: {e}"),
    }
}

pub fn has_bit(mask: &str, bit: u16) -> bool {
    let words: Vec<&str> = mask.split_whitespace().collect();
    let from_end = usize::from(bit) / 64;
    let Some(word) = words.len().checked_sub(from_end + 1).map(|i| words[i]) else {
        return false;
    };
    u64::from_str_radix(word, 16).is_ok_and(|w| w >> (bit % 64) & 1 == 1)
}

pub fn rumble_node(sysfs: &Path) -> Option<String> {
    let dir = first_dir(&sysfs.join("class/input"), |node| {
        fs::read_to_string(node.join("device/capabilities/ff"))
            .is_ok_and(|ff| has_bit(&ff, FF_RUMBLE))
    })?;
    Some(dir.file_name()?.to_string_lossy().into_owned())
}

pub fn motor_change(strength: u16, running: bool) -> Option<bool> {
    match (strength > 0, running) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// How long one on-and-off of the motor takes when it runs at less than full strength: the
/// motor knows only on and off, so a weaker buzz is it on for part of each period.
const PWM_PERIOD_MS: u64 = 20;

/// The motor run from a thread of its own, at the strength last asked for: full on, off, or
/// switched on and off each period for the share of it the strength is of the most.
struct Drive {
    name: String,
    to: std::sync::mpsc::Sender<u16>,
    strength: u16,
}

impl Drive {
    fn start(mut motor: Motor) -> Drive {
        let name = motor.name();
        let (to, from) = std::sync::mpsc::channel::<u16>();
        std::thread::spawn(move || {
            let mut strength = 0u16;
            loop {
                let next = match strength {
                    0 | u16::MAX => {
                        motor.play(strength > 0);
                        from.recv().ok()
                    }
                    _ => {
                        let on = PWM_PERIOD_MS * u64::from(strength) / u64::from(u16::MAX);
                        let on = on.max(1);
                        motor.play(true);
                        match from.recv_timeout(Duration::from_millis(on)) {
                            Ok(s) => Some(s),
                            Err(RecvTimeoutError::Disconnected) => None,
                            Err(RecvTimeoutError::Timeout) => {
                                motor.play(false);
                                match from.recv_timeout(Duration::from_millis(PWM_PERIOD_MS - on)) {
                                    Ok(s) => Some(s),
                                    Err(RecvTimeoutError::Disconnected) => None,
                                    Err(RecvTimeoutError::Timeout) => Some(strength),
                                }
                            }
                        }
                    }
                };
                match next {
                    Some(s) => {
                        if strength == 0 && s > 0 {
                            motor.rearm();
                        }
                        strength = s;
                    }
                    None => return,
                }
            }
        });
        Drive {
            name,
            to,
            strength: 0,
        }
    }

    fn set(&mut self, strength: u16) {
        if strength != self.strength {
            self.strength = strength;
            let _ = self.to.send(strength);
        }
    }
}

/// The rumble motor: a force feedback node where the kernel offers one, or the PMIC's motor
/// pin, which the Anbernic kernel exposes as a power supply's `moto` file instead.
enum Motor {
    Ff(FfMotor),
    Pin(PinMotor),
}

impl Motor {
    fn open(sysfs: &Path) -> Option<Motor> {
        FfMotor::open(sysfs)
            .map(Motor::Ff)
            .or_else(|| PinMotor::find(sysfs).map(Motor::Pin))
    }

    fn name(&self) -> String {
        match self {
            Motor::Ff(m) => m.name.clone(),
            Motor::Pin(m) => m.path.display().to_string(),
        }
    }

    /// Has the next start upload the effect again, at the start of each buzz.
    fn rearm(&mut self) {
        if let Motor::Ff(m) = self {
            m.armed = false;
        }
    }

    fn play(&mut self, on: bool) {
        let running = match self {
            Motor::Ff(m) => m.running,
            Motor::Pin(m) => m.running,
        };
        if on == running {
            return;
        }
        match self {
            Motor::Ff(m) => m.play(on),
            Motor::Pin(m) => m.play(on),
        }
    }
}

pub fn motor_pin(sysfs: &Path) -> Option<PathBuf> {
    first_dir(&sysfs.join("class/power_supply"), |d| {
        d.join("moto").is_file()
    })
    .map(|d| d.join("moto"))
}

struct PinMotor {
    path: PathBuf,
    running: bool,
}

impl PinMotor {
    fn find(sysfs: &Path) -> Option<PinMotor> {
        Some(PinMotor {
            path: motor_pin(sysfs)?,
            running: false,
        })
    }

    fn play(&mut self, on: bool) {
        match fs::write(&self.path, if on { "1" } else { "0" }) {
            Ok(()) => self.running = on,
            Err(e) => eprintln!("cartridge: rumble {}: {e}", self.path.display()),
        }
    }
}

impl Drop for PinMotor {
    fn drop(&mut self) {
        if self.running {
            self.play(false);
        }
    }
}

struct FfMotor {
    node: fs::File,
    name: String,
    id: i16,
    running: bool,
    /// Whether the effect was uploaded since the buzz began.
    armed: bool,
}

#[repr(C)]
#[derive(Default)]
struct FfTrigger {
    button: u16,
    interval: u16,
}

#[repr(C)]
#[derive(Default)]
struct FfReplay {
    length: u16,
    delay: u16,
}

#[repr(C)]
#[derive(Default)]
struct FfRumble {
    strong: u16,
    weak: u16,
}

#[repr(C)]
struct FfEffect {
    kind: u16,
    id: i16,
    direction: u16,
    trigger: FfTrigger,
    replay: FfReplay,
    _align: u16,
    rumble: FfRumble,
    _tail: [u8; 28],
}

#[repr(C)]
struct FfEvent {
    sec: i64,
    usec: i64,
    kind: u16,
    code: u16,
    value: i32,
}

extern "C" {
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
}

/// Uploads the full-strength rumble as effect `id`, or as a new one for -1, and returns its id.
fn upload(node: &fs::File, id: i16) -> std::io::Result<i16> {
    let mut effect = FfEffect {
        kind: FF_RUMBLE,
        id,
        direction: 0,
        trigger: FfTrigger::default(),
        replay: FfReplay::default(),
        _align: 0,
        rumble: FfRumble {
            strong: u16::MAX,
            weak: u16::MAX,
        },
        _tail: [0; 28],
    };
    let rc = unsafe {
        ioctl(
            node.as_raw_fd(),
            EVIOCSFF,
            &mut effect as *mut FfEffect as *mut c_void,
        )
    };
    if rc < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(effect.id)
}

impl FfMotor {
    fn open(sysfs: &Path) -> Option<FfMotor> {
        let name = rumble_node(sysfs)?;
        let node = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(Path::new(DEV_INPUT).join(&name))
            .map_err(|e| eprintln!("cartridge: rumble {name}: {e}"))
            .ok()?;
        let id = upload(&node, -1)
            .map_err(|e| eprintln!("cartridge: rumble {name}: {e}"))
            .ok()?;
        Some(FfMotor {
            node,
            name,
            id,
            running: false,
            armed: true,
        })
    }

    /// Starts or stops the motor. The effect is uploaded again at the start of each buzz: the
    /// ANBERNIC-keys driver drops it when another handle on its node closes, as the input
    /// reader's does, and a start of an effect it no longer has does nothing.
    fn play(&mut self, on: bool) {
        if on && !self.armed {
            match upload(&self.node, self.id).or_else(|_| upload(&self.node, -1)) {
                Ok(id) => {
                    self.id = id;
                    self.armed = true;
                }
                Err(e) => {
                    eprintln!("cartridge: rumble {}: {e}", self.name);
                    return;
                }
            }
        }
        let ev = FfEvent {
            sec: 0,
            usec: 0,
            kind: EV_FF,
            code: self.id as u16,
            value: i32::from(on),
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(&ev as *const FfEvent as *const u8, size_of::<FfEvent>())
        };
        match (&self.node).write_all(bytes) {
            Ok(()) => self.running = on,
            Err(e) => eprintln!("cartridge: rumble: {e}"),
        }
    }
}

impl Drop for FfMotor {
    fn drop(&mut self) {
        if self.running {
            self.play(false);
        }
    }
}

fn first_dir(parent: &Path, keep: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let mut names: Vec<PathBuf> = fs::read_dir(parent)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    names.sort();
    names.into_iter().find(|p| keep(p))
}

fn is_battery(dir: &Path) -> bool {
    fs::read_to_string(dir.join("type")).is_ok_and(|t| t.trim() == "Battery")
        && dir.join("capacity").is_file()
}

fn read_number(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn charge_at(dir: &Path) -> Charge {
    let Ok(text) = fs::read_to_string(dir.join("status")) else {
        return Charge::Unknown;
    };
    match text.trim() {
        "Charging" => Charge::Charging,
        "Discharging" => Charge::Discharging,
        "Full" => Charge::Full,
        _ => Charge::Unknown,
    }
}

/// Whether the jack has a plug in, by its detect pin as /sys/kernel/debug/gpio shows it: the
/// H700's "Headphone detection", or the GKD 350H Ultra's "avrman-hp-det" (gpio-134), both high
/// with one in.
pub fn headphones_in(gpio: &str) -> bool {
    gpio.lines()
        .find(|l| l.contains("|Headphone detection") || l.contains("|avrman-hp-det"))
        .and_then(|l| l.rsplit_once(')'))
        .is_some_and(|(_, state)| state.split_whitespace().nth(1) == Some("hi"))
}

/// Takes Wi-Fi and Bluetooth down before the machine is taken down. The RTL8821CS's driver hangs
/// the kernel's own shutdown, and so the reboot, when it has just gone into its power saving, as
/// it does after scanning for networks (Settings > Network): rcK runs to its end, every process
/// gone, and the console never resets. So the driver is let go of here, from user space, while
/// it is still awake: wpa_supplicant and the DHCP client stop first (wpa_supplicant puts the
/// interface back up as it goes, and a TERM is sometimes not enough for wpa_cli), each wireless
/// interface goes down, and its device is unbound from the driver, which takes it down cleanly,
/// so the kernel's shutdown has nothing of it left to take down.
fn quiet_radios() {
    let pids = processes(&["wpa_supplicant", "wpa_cli", "udhcpc"]);
    for signal in ["-TERM", "-KILL"] {
        let left: Vec<u32> = pids
            .iter()
            .copied()
            .filter(|pid| Path::new(&format!("/proc/{pid}")).exists())
            .collect();
        for pid in &left {
            let _ = Command::new("kill")
                .args([signal, &pid.to_string()])
                .status();
        }
        // a moment for them to go, wpa_supplicant leaving the network as it does
        for _ in 0..10 {
            if left
                .iter()
                .all(|pid| !Path::new(&format!("/proc/{pid}")).exists())
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    // each interface's device and its driver, read before any is unbound, when they go
    let mut unbind: Vec<(PathBuf, String)> = Vec::new();
    for iface in wireless_interfaces() {
        let device = fs::read_link(iface.join("device"))
            .ok()
            .and_then(|d| d.file_name()?.to_str().map(str::to_string));
        let driver = fs::canonicalize(iface.join("device/driver")).ok();
        if let Some(name) = iface.file_name().and_then(|n| n.to_str()) {
            let _ = Command::new("ifconfig").args([name, "down"]).status();
        }
        if let (Some(driver), Some(device)) = (driver, device) {
            if !unbind.contains(&(driver.clone(), device.clone())) {
                unbind.push((driver, device));
            }
        }
    }
    for (driver, device) in &unbind {
        let _ = fs::write(driver.join("unbind"), device);
    }
    if Path::new("/sys/class/bluetooth/hci0").exists() {
        let _ = Command::new("hciconfig").args(["hci0", "down"]).status();
    }
}

/// The handheld's wireless network interfaces, as /sys/class/net lists them.
fn wireless_interfaces() -> Vec<PathBuf> {
    fs::read_dir("/sys/class/net")
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("wireless").exists())
        .collect()
}

/// The processes running any of the programs `names`, as /proc names them.
fn processes(names: &[&str]) -> Vec<u32> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let comm = fs::read_to_string(entry.path().join("comm")).ok()?;
            names.contains(&comm.trim()).then_some(pid)
        })
        .collect()
}

impl DevicePlatform {
    fn write_backlight(&self, value: u32) {
        let Some(backlight) = &self.backlight else {
            return;
        };
        let write = |file: PathBuf, body: String| {
            if let Err(e) = fs::write(&file, body) {
                eprintln!("cartridge: {}: {e}", file.display());
            }
        };
        match backlight {
            Backlight::Class(dir) => write(dir.join("brightness"), value.to_string()),
            Backlight::Dispdbg(dir) => {
                write(dir.join("name"), "lcd0".to_string());
                write(dir.join("command"), "setbl".to_string());
                write(dir.join("param"), value.to_string());
                write(dir.join("start"), "1".to_string());
            }
        }
    }
}

impl Platform for DevicePlatform {
    fn supports_high_refresh(&self) -> bool {
        self.refresh.is_some()
    }

    fn set_high_refresh(&mut self, high: bool) -> bool {
        self.refresh.as_mut().is_some_and(|r| r.set(high))
    }

    fn high_refresh_enabled(&self) -> bool {
        self.refresh.as_ref().is_some_and(PanelRefresh::enabled)
    }

    fn resume_display(&mut self) {
        if let Some(refresh) = &mut self.refresh {
            refresh.resume();
        }
    }

    fn headphones(&self) -> bool {
        fs::read_to_string(self.sysfs.join("kernel/debug/gpio")).is_ok_and(|g| headphones_in(&g))
    }

    fn set_backlight(&mut self, step: u8) {
        let value = self.curve.value(step, self.max_brightness);
        self.write_backlight(value);
    }

    fn backlight_off(&mut self) {
        self.write_backlight(0);
    }

    fn set_cpu_cap(&mut self, khz: Option<u32>) {
        // every cluster: on a big.LITTLE chip (the RK3576's A53s and A72s) the game may run on
        // either, and a cap measured on the H700's A53s is more than the A72s need
        for policy in cpufreq_policies(&self.sysfs) {
            let Some(top) = read_number(&policy.join("cpuinfo_max_freq")) else {
                continue;
            };
            let want = khz.map_or(top, |k| k.min(top));
            // a clock the CPU does not have is rounded down by the kernel, which on a coarse
            // table (the RK3566's 600 then 816 MHz) is well under what the system was measured
            // to need: round up to the next step it has instead
            let steps = fs::read_to_string(policy.join("scaling_available_frequencies"))
                .unwrap_or_default();
            let want = clock_at_least(&steps, want).unwrap_or(want);
            match fs::write(policy.join("scaling_max_freq"), want.to_string()) {
                Ok(()) => eprintln!("cartridge: cpu cap {want} kHz on {}", policy.display()),
                Err(e) => eprintln!("cartridge: cpu cap {want} on {}: {e}", policy.display()),
            }
        }
    }

    fn battery(&self) -> Option<Battery> {
        let dir = self.battery.as_ref()?;
        let percent = read_number(&dir.join("capacity"))?;
        Some(Battery {
            percent: percent.min(100) as u8,
            charge: charge_at(dir),
        })
    }

    fn charge(&self) -> Charge {
        self.battery
            .as_ref()
            .map_or(Charge::Unknown, |dir| charge_at(dir))
    }

    fn set_led(&mut self, state: LedState) {
        let Some(led) = &self.led else {
            return;
        };
        match led {
            Led::Multi(dir) => {
                let (r, g, b) = match state {
                    LedState::Off => (0, 0, 0),
                    LedState::Running | LedState::Charged => (0, 255, 0),
                    LedState::Low => (255, 0, 0),
                    LedState::Charging => (255, 140, 0),
                };
                let _ = fs::write(dir.join("multi_intensity"), format!("{r} {g} {b}\n"));
                let _ = fs::write(dir.join("brightness"), "255\n");
            }
            Led::Mono { dir, max } => {
                let on = !matches!(state, LedState::Off | LedState::Low);
                let value = if on { *max } else { 0 };
                let _ = fs::write(dir.join("brightness"), format!("{value}\n"));
            }
        }
    }

    fn restart(&mut self) -> ! {
        self.breadcrumb("restart: reached cartridge, about to sync");
        quiet_radios();
        let _ = Command::new("sync").status();
        self.breadcrumb("restart: sync returned, about to signal init");
        let _ = Command::new("reboot").status();
        std::thread::sleep(Duration::from_secs(10));
        std::process::exit(0)
    }

    fn card_read_only(&self) -> bool {
        fs::read_to_string("/proc/mounts").is_ok_and(|m| read_only_in(&m, &self.root))
    }

    fn repair_card(&mut self) -> ! {
        let mount = fs::read_to_string("/proc/mounts")
            .ok()
            .and_then(|m| card_mount_in(&m, &self.root));
        match (mount, stage_repair(&self.root, Path::new(REPAIR_STAGE))) {
            (Some(m), Ok(script)) => {
                self.breadcrumb("repair: handing the card to repair.sh");
                use std::os::unix::process::CommandExt;
                let e = Command::new("/bin/sh")
                    .arg(&script)
                    .arg(&m.device)
                    .arg(&m.point)
                    .arg(&m.fs)
                    .exec();
                eprintln!("cartridge: repair: {e}");
            }
            (None, _) => eprintln!(
                "cartridge: repair: no block device under {}",
                self.root.display()
            ),
            (_, Err(e)) => eprintln!("cartridge: repair: {e}"),
        }
        self.restart()
    }

    fn take_repair_result(&mut self) -> Option<RepairResult> {
        take_repair_result(Path::new(REPAIR_RESULT))
    }

    fn poweroff(&mut self) -> ! {
        self.breadcrumb("poweroff: reached cartridge, about to sync");
        self.battery_off_line();
        quiet_radios();
        let _ = Command::new("sync").status();
        self.breadcrumb("poweroff: sync returned, about to signal init");
        let _ = Command::new("poweroff").status();
        self.breadcrumb("poweroff: signalled init, waiting for it to take the machine down");
        std::thread::sleep(Duration::from_secs(10));
        std::process::exit(0)
    }

    fn root(&self) -> &Path {
        &self.root
    }

    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    fn set_clock(&mut self, secs: i64) {
        ran(
            "date",
            Command::new("date").arg(format!("-s@{secs}")).status(),
        );
        ran(
            "hwclock",
            Command::new("hwclock").args(["-w", "-u"]).status(),
        );
    }

    fn relink_adb(&mut self) -> bool {
        let gadget = self.sysfs.join("kernel/config/usb_gadget/g1/UDC");
        if !gadget.is_file() {
            return false;
        }
        let Some(udc) = first_dir(&self.sysfs.join("class/udc"), |_| true) else {
            return false;
        };
        let Some(name) = udc.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return false;
        };
        let _ = fs::write(&gadget, "\n");
        match fs::write(&gadget, &name) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("cartridge: adb {}: {e}", gadget.display());
                false
            }
        }
    }

    fn set_rumble(&mut self, strength: u16) {
        if let Some(motor) = &mut self.motor {
            motor.set(strength);
        }
    }
}

struct MountLine<'a> {
    device: &'a str,
    point: &'a Path,
    fs: &'a str,
    options: &'a str,
}

/// The mount `path` lies under in `mounts`, as /proc/mounts lists them: the deepest.
fn closest_mount<'a>(mounts: &'a str, path: &Path) -> Option<MountLine<'a>> {
    // the card's path may be a link to where it is mounted (BasedOS mounts it at /mnt/SDCARD
    // and links /mnt/sdcard there): the mount is the link's target's, not the read-only root's
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path = real.as_path();
    mounts
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let device = f.next()?;
            let point = Path::new(f.next()?);
            let fs = f.next()?;
            let options = f.next()?;
            path.starts_with(point).then_some(MountLine {
                device,
                point,
                fs,
                options,
            })
        })
        .max_by_key(|m| m.point.as_os_str().len())
}

/// Whether `path` lies on a read-only mount in `mounts`.
pub fn read_only_in(mounts: &str, path: &Path) -> bool {
    closest_mount(mounts, path).is_some_and(|m| m.options.split(',').any(|o| o == "ro"))
}

/// The block device, mount point and filesystem of the card `path` lies on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardMount {
    pub device: String,
    pub point: PathBuf,
    pub fs: String,
}

pub fn card_mount_in(mounts: &str, path: &Path) -> Option<CardMount> {
    let m = closest_mount(mounts, path)?;
    m.device.starts_with("/dev/").then(|| CardMount {
        device: m.device.to_owned(),
        point: m.point.to_path_buf(),
        fs: m.fs.to_owned(),
    })
}

/// Copies the repair script, and the exFAT checker where the card has one, off the card into
/// `stage`, so they still run once the card is unmounted.
pub fn stage_repair(root: &Path, stage: &Path) -> std::io::Result<PathBuf> {
    let system = root.join("System");
    fs::create_dir_all(stage)?;
    let script = stage.join(REPAIR_SCRIPT);
    fs::copy(system.join(REPAIR_SCRIPT), &script)?;
    let fsck = system.join(FSCK_EXFAT);
    if fsck.exists() {
        use std::os::unix::fs::PermissionsExt;
        let staged = stage.join(FSCK_EXFAT);
        fs::copy(&fsck, &staged)?;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))?;
    }
    Ok(script)
}

/// How the last repair went, from the file `repair.sh` left, which is taken so it is told once.
pub fn take_repair_result(file: &Path) -> Option<RepairResult> {
    let text = fs::read_to_string(file).ok()?;
    let _ = fs::remove_file(file);
    Some(match text.trim() {
        "repaired" => RepairResult::Repaired,
        "clean" => RepairResult::Clean,
        _ => RepairResult::Failed,
    })
}

/// The dimmest backlight that still shows a picture, as a share of the brightest.
const BACKLIGHT_FLOOR: f32 = 0.02;

/// The backlight's value at `step` of 0 to [`BACKLIGHT_STEPS`], out of `max`: from the floor at 0
/// to `max` at the top, the steps squared so the dim end, where the eye tells them apart best,
/// gets the small ones.
pub fn backlight_value(step: u8, max: u32) -> u32 {
    BacklightCurve::SQUARED.value(step, max)
}

/// How a handheld's backlight steps go from dim to bright: from `floor`, a share of the top, at
/// step 0, to the top, along `t` to the power of `power`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BacklightCurve {
    pub floor: f32,
    pub power: f32,
}

impl BacklightCurve {
    /// A backlight whose light follows its value: the steps squared, the dim end finest.
    pub const SQUARED: BacklightCurve = BacklightCurve {
        floor: BACKLIGHT_FLOOR,
        power: 2.0,
    };
    /// The GKD 350H Ultra's, whose light already follows the eye: under raw 36 of 255 it looks
    /// no darker, and above it each step is as visible as the last, so the steps are even from
    /// there (the 2026-11-29 squared curve spent its bottom seven on what looked one).
    pub const GKD: BacklightCurve = BacklightCurve {
        floor: 36.0 / 255.0,
        power: 1.0,
    };

    /// The curve for the BaseOS model `target`.
    pub fn for_target(target: Option<&str>) -> BacklightCurve {
        match target {
            Some(t) if t.to_ascii_lowercase().starts_with("gkd") => BacklightCurve::GKD,
            _ => BacklightCurve::SQUARED,
        }
    }

    /// The backlight's value at `step` of 0 to [`BACKLIGHT_STEPS`], out of `max`.
    pub fn value(self, step: u8, max: u32) -> u32 {
        let t = f32::from(step.min(BACKLIGHT_STEPS)) / f32::from(BACKLIGHT_STEPS);
        let share = self.floor + (1.0 - self.floor) * t.powf(self.power);
        ((max as f32 * share).round() as u32).clamp(1, max.max(1))
    }
}

/// The lowest of the clocks in `steps` (kHz, as cpufreq lists them) that is at least `want`, or
/// the highest if none is; None for an empty list.
pub fn clock_at_least(steps: &str, want: u32) -> Option<u32> {
    let steps: Vec<u32> = steps
        .split_whitespace()
        .filter_map(|s| s.parse().ok())
        .collect();
    steps
        .iter()
        .copied()
        .filter(|&f| f >= want)
        .min()
        .or_else(|| steps.iter().copied().max())
}

/// The cpufreq policies under `sysfs`, one to a cluster, in order.
fn cpufreq_policies(sysfs: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(sysfs.join("devices/system/cpu/cpufreq"))
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("policy"))
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

/// The CPUs of the fastest cluster, by their top clock, where the clusters differ: the A72s of
/// the RK3576 beside its A53s. None where every CPU is alike (the H700) or nothing is known.
pub fn fastest_cpus(sysfs: &Path) -> Option<Vec<usize>> {
    let clusters: Vec<(u32, Vec<usize>)> = cpufreq_policies(sysfs)
        .iter()
        .filter_map(|p| {
            let top = read_number(&p.join("cpuinfo_max_freq"))?;
            let cpus = fs::read_to_string(p.join("related_cpus")).ok()?;
            let cpus: Vec<usize> = cpus.split_whitespace().filter_map(|c| c.parse().ok()).collect();
            (!cpus.is_empty()).then_some((top, cpus))
        })
        .collect();
    let top = clusters.iter().map(|c| c.0).max()?;
    if clusters.iter().all(|c| c.0 == top) {
        return None;
    }
    Some(
        clusters
            .into_iter()
            .filter(|c| c.0 == top)
            .flat_map(|c| c.1)
            .collect(),
    )
}
