//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there, plus its own pins.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for it on the bar.
    Number { Fullest, Session, Week, Month }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names, Labels }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// How a resource value is shown: off, as a number, as a chart, or both.
    MeterShow { Off, Number, Chart, Both }
);
impl MeterShow {
    pub fn number(self) -> bool {
        matches!(self, MeterShow::Number | MeterShow::Both)
    }
    pub fn chart(self) -> bool {
        matches!(self, MeterShow::Chart | MeterShow::Both)
    }
}
fn legacy_meter(number: bool, chart: bool) -> MeterShow {
    match (number, chart) {
        (true, true) => MeterShow::Both,
        (true, false) => MeterShow::Number,
        (false, true) => MeterShow::Chart,
        (false, false) => MeterShow::Off,
    }
}
#[derive(Deserialize)]
#[serde(untagged)]
enum ShowOrFlag {
    Flag(bool),
    Show(MeterShow),
}
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lang {
    #[default]
    Auto,
    #[serde(alias = "pl")]
    En,
    Zh,
}
impl Lang {
    pub const ALL: &'static [Lang] = &[Lang::Auto, Lang::En, Lang::Zh];
}
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });
choice!(
    /// How the Start menu lines up over the Start button.
    StartAlign { Center, Left }
);
choice!(
    /// Which screen the Start menu opens on when called with the keyboard.
    StartScreen { Primary, Active, Mouse }
);
choice!(
    /// Which screen's windows Alt+Tab lists and where the switcher appears.
    /// `All` lists every window and shows the switcher on every screen.
    AltTabScreen { All, Active, Mouse }
);
choice!(
    /// Which GPU memory figure is shown when GPU memory display is on.
    VramShow { Used, Total, UsedTotal }
);

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

/// Pinned folders in Start go by their path with this in front.
pub const FOLDER_PIN: &str = "folder:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Tray,
    Apps,
    Memory,
    Cpu,
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Battery,
    DynamicLock,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Tray,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Battery,
        Island::DynamicLock,
    ];
    /// Kept in the layout while present: tight space drops the widgets before these.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

/// A named folder of pinned items in Start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartGroup {
    pub name: String,
    pub items: Vec<String>,
}

/// Pinned items and groups in the Start menu. Shared by every screen, unlike the bar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartCfg {
    pub pins: Option<Vec<String>>,
    pub groups: Vec<StartGroup>,
    pub layout: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub start: StartCfg,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub cpu: CpuCfg,
    pub gpu: GpuCfg,
    pub memory: MemoryCfg,
    pub disk: DiskCfg,
    pub network: NetworkCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub battery: BatteryCfg,
    pub profiles: Profiles,
    pub lock: LockCfg,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Which screen the Win key opens Start on when there is more than one.
    pub start_screen: StartScreen,
    /// Which screen's windows Alt+Tab lists, and where the switcher appears.
    pub alt_tab_screen: AltTabScreen,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// Whether the bar is shown on the screen using this layout.
    pub shown: bool,
    /// Which apps appear on this screen's bar: all, or only its own.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    /// How Start lines up above its button; saved with the bar profile.
    pub start_align: StartAlign,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    /// App ids. `None` until the first start copies the Windows taskbar's pins here once.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// Keys of tray icons shown directly on the bar's System tray island.
    pub tray_pins: Vec<String>,
    /// Order of tray icon keys; missing keys follow in the taskbar's order.
    pub tray_order: Vec<String>,
    /// Show a button on the tray island that opens the unpinned icons.
    pub tray_all: bool,
    /// Show the background tray icons in the quick settings panel.
    pub quick_tray: bool,
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    /// Pin a tray icon to the bar, or unpin it; the tray island comes along when needed.
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// Show the playing media on the Home island (the pill).
    pub island_media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// Smallest height of the to-do and notifications list, in interface units.
    pub min_height: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CpuView {
    pub usage: MeterShow,
    pub temp: MeterShow,
    pub power: MeterShow,
    /// On the island, stack the readings in two lines of smaller text and halve the charts.
    pub compact: bool,
}
impl Default for CpuView {
    fn default() -> Self {
        Self { usage: MeterShow::Both, temp: MeterShow::Both, power: MeterShow::Both, compact: false }
    }
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct CpuViewRaw {
    usage: Option<MeterShow>,
    temp: Option<ShowOrFlag>,
    power: Option<ShowOrFlag>,
    compact: Option<bool>,
    usage_chart: Option<bool>,
    temp_chart: Option<bool>,
    power_chart: Option<bool>,
}
impl<'de> Deserialize<'de> for CpuView {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = CpuViewRaw::deserialize(d)?;
        let usage = r.usage.unwrap_or_else(|| legacy_meter(true, r.usage_chart.unwrap_or(true)));
        let with_chart = |v: Option<ShowOrFlag>, chart: Option<bool>| {
            let chart = chart.unwrap_or(true);
            match v {
                Some(ShowOrFlag::Show(m)) => m,
                Some(ShowOrFlag::Flag(on)) => legacy_meter(on, on && chart),
                None => legacy_meter(true, chart),
            }
        };
        Ok(Self { usage, temp: with_chart(r.temp, r.temp_chart), power: with_chart(r.power, r.power_chart), compact: r.compact.unwrap_or(false) })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CpuCfg {
    pub island: CpuView,
    pub panel: CpuView,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GpuView {
    pub usage: MeterShow,
    pub temp: MeterShow,
    pub memory: MeterShow,
    pub vram: VramShow,
    pub power: MeterShow,
    /// On the island, stack the readings in two lines of smaller text and halve the chart.
    pub compact: bool,
}
impl Default for GpuView {
    fn default() -> Self {
        Self { usage: MeterShow::Both, temp: MeterShow::Number, memory: MeterShow::Number, vram: VramShow::UsedTotal, power: MeterShow::Number, compact: false }
    }
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct GpuViewRaw {
    usage: Option<MeterShow>,
    temp: Option<ShowOrFlag>,
    memory: Option<ShowOrFlag>,
    vram: Option<VramShow>,
    power: Option<ShowOrFlag>,
    compact: Option<bool>,
    usage_chart: Option<bool>,
}
impl<'de> Deserialize<'de> for GpuView {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = GpuViewRaw::deserialize(d)?;
        let one = |v: Option<ShowOrFlag>, default: MeterShow| match v {
            Some(ShowOrFlag::Show(m)) => m,
            Some(ShowOrFlag::Flag(on)) => legacy_meter(on, false),
            None => default,
        };
        Ok(Self {
            usage: r.usage.unwrap_or_else(|| legacy_meter(true, r.usage_chart.unwrap_or(true))),
            temp: one(r.temp, MeterShow::Number),
            memory: one(r.memory, MeterShow::Number),
            vram: r.vram.unwrap_or(VramShow::UsedTotal),
            power: one(r.power, MeterShow::Number),
            compact: r.compact.unwrap_or(false),
        })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GpuCfg {
    pub island: GpuView,
    pub panel: GpuView,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MemoryIslandView {
    pub percent: MeterShow,
    pub used: MeterShow,
    pub total: MeterShow,
    /// Stack the readings in two lines of smaller text and halve the chart.
    pub compact: bool,
}
impl Default for MemoryIslandView {
    fn default() -> Self {
        Self { percent: MeterShow::Both, used: MeterShow::Number, total: MeterShow::Off, compact: false }
    }
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct MemoryIslandRaw {
    percent: Option<ShowOrFlag>,
    used: Option<ShowOrFlag>,
    total: Option<ShowOrFlag>,
    chart: Option<bool>,
    compact: Option<bool>,
}
impl<'de> Deserialize<'de> for MemoryIslandView {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = MemoryIslandRaw::deserialize(d)?;
        let chart = r.chart.unwrap_or(true);
        let percent = match r.percent {
            Some(ShowOrFlag::Show(m)) => m,
            Some(ShowOrFlag::Flag(on)) => legacy_meter(on, chart),
            None => legacy_meter(true, chart),
        };
        let one = |v: Option<ShowOrFlag>, default: MeterShow| match v {
            Some(ShowOrFlag::Show(m)) => m,
            Some(ShowOrFlag::Flag(on)) => legacy_meter(on, false),
            None => default,
        };
        Ok(Self { percent, used: one(r.used, MeterShow::Number), total: one(r.total, MeterShow::Off), compact: r.compact.unwrap_or(false) })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MemoryPanelView {
    pub percent: MeterShow,
    pub used: MeterShow,
    pub total: MeterShow,
    pub processes: bool,
}
impl Default for MemoryPanelView {
    fn default() -> Self {
        Self { percent: MeterShow::Both, used: MeterShow::Number, total: MeterShow::Number, processes: true }
    }
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct MemoryPanelRaw {
    percent: Option<ShowOrFlag>,
    used: Option<ShowOrFlag>,
    total: Option<ShowOrFlag>,
    chart: Option<bool>,
    processes: Option<bool>,
}
impl<'de> Deserialize<'de> for MemoryPanelView {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = MemoryPanelRaw::deserialize(d)?;
        let chart = r.chart.unwrap_or(true);
        let percent = match r.percent {
            Some(ShowOrFlag::Show(m)) => m,
            Some(ShowOrFlag::Flag(on)) => legacy_meter(on, chart),
            None => legacy_meter(true, chart),
        };
        let one = |v: Option<ShowOrFlag>, default: MeterShow| match v {
            Some(ShowOrFlag::Show(m)) => m,
            Some(ShowOrFlag::Flag(on)) => legacy_meter(on, false),
            None => default,
        };
        Ok(Self { percent, used: one(r.used, MeterShow::Number), total: one(r.total, MeterShow::Number), processes: r.processes.unwrap_or(true) })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryCfg {
    pub island: MemoryIslandView,
    pub panel: MemoryPanelView,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiskIslandView {
    pub free: MeterShow,
    pub active: MeterShow,
    /// Stack the readings in two lines of smaller text and halve the charts.
    pub compact: bool,
}
impl Default for DiskIslandView {
    fn default() -> Self {
        Self { free: MeterShow::Number, active: MeterShow::Off, compact: false }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiskPanelView {
    pub free: MeterShow,
    pub active: MeterShow,
}
impl Default for DiskPanelView {
    fn default() -> Self {
        Self { free: MeterShow::Number, active: MeterShow::Number }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiskCfg {
    pub island: DiskIslandView,
    pub panel: DiskPanelView,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkIslandView {
    pub down: MeterShow,
    pub up: MeterShow,
    /// Stack the readings in two lines of smaller text and halve the charts.
    pub compact: bool,
}
impl Default for NetworkIslandView {
    fn default() -> Self {
        Self { down: MeterShow::Number, up: MeterShow::Number, compact: false }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkPanelView {
    pub down: MeterShow,
    pub up: MeterShow,
}
impl Default for NetworkPanelView {
    fn default() -> Self {
        Self { down: MeterShow::Both, up: MeterShow::Both }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkCfg {
    pub island: NetworkIslandView,
    pub panel: NetworkPanelView,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    /// Regular expressions that hide notifications; see `notify_filter`.
    pub filters: Vec<NotifyFilter>,
}

/// A notification hidden when every filled field matches. Empty fields match anything.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifyFilter {
    pub app: String,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Ask OpenCode Go for the allowance of the account OpenCode is signed in to.
    pub opencode: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    /// Which limits stand on the bar. Older files had a single `number`.
    #[serde(alias = "number", deserialize_with = "number_list")]
    pub numbers: Vec<Number>,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

/// Battery Hub's device battery levels: what not to show, and how much of it on the bar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BatteryCfg {
    /// Ids of devices not shown on the bar or in the panel.
    pub hidden: Vec<String>,
    /// Show every device on the bar, not only the one with the lowest level.
    pub all_on_bar: bool,
    /// Leave device names off the bar, showing only their icon and level.
    pub hide_names: bool,
    /// Stack several devices over two rows of smaller text; one device keeps its normal look.
    pub compact: bool,
    /// Show the device's active configuration/profile name on the bar after its percentage.
    pub show_profile: bool,
    /// Battery Hub's executable, for opening it. Empty uses the path Battery Hub saved.
    pub exe: String,
    /// Custom display names by device id; empty or missing uses the name Battery Hub reports.
    pub names: BTreeMap<String, String>,
    /// Icons by device id: a built-in kind (`mouse`, `keyboard`, `headset`, `gamepad`,
    /// `speaker`) or a picture file; missing uses the device's kind.
    pub icons: BTreeMap<String, String>,
}
impl Default for BatteryCfg {
    fn default() -> Self {
        Self { hidden: Vec::new(), all_on_bar: false, hide_names: false, compact: false, show_profile: true, exe: String::new(), names: BTreeMap::new(), icons: BTreeMap::new() }
    }
}

/// Dynamic lock: lock the computer when the paired phone's Bluetooth signal goes away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LockCfg {
    pub enabled: bool,
    /// Windows device id of the paired phone; empty until one is chosen.
    pub device: String,
    /// Name of the phone as shown in the interface.
    pub name: String,
    /// Seconds without the phone before locking.
    pub absent_secs: u32,
    /// Require the computer to be idle this many seconds before locking; 0 turns this off.
    pub idle_secs: u32,
}

impl Default for LockCfg {
    fn default() -> Self {
        Self { enabled: false, device: String::new(), name: String::new(), absent_secs: 45, idle_secs: 30 }
    }
}

/// A named snapshot of every per-screen setting: the bar, panels and islands.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub cpu: CpuCfg,
    pub gpu: GpuCfg,
    pub memory: MemoryCfg,
    pub disk: DiskCfg,
    pub network: NetworkCfg,
    pub alerts: Alerts,
    pub feeds: Feeds,
    pub ai: Ai,
    pub battery: BatteryCfg,
}

impl Profile {
    /// Everything one screen uses, or the current settings when it has no profile.
    fn capture(c: &Config, monitor: Option<&str>) -> Profile {
        match monitor {
            Some(m) => Profile {
                bar: c.bar_for(m).clone(),
                home: c.home_for(m).clone(),
                weather: c.weather_for(m).clone(),
                search: c.search_for(m).clone(),
                cpu: c.cpu_for(m).clone(),
                gpu: c.gpu_for(m).clone(),
                memory: c.memory_for(m).clone(),
                disk: c.disk_for(m).clone(),
                network: c.network_for(m).clone(),
                alerts: c.alerts_for(m).clone(),
                feeds: c.feeds_for(m).clone(),
                ai: c.ai_for(m).clone(),
                battery: c.battery_for(m).clone(),
            },
            None => Profile {
                bar: c.bar.clone(),
                home: c.home.clone(),
                weather: c.weather.clone(),
                search: c.search.clone(),
                cpu: c.cpu.clone(),
                gpu: c.gpu.clone(),
                memory: c.memory.clone(),
                disk: c.disk.clone(),
                network: c.network.clone(),
                alerts: c.alerts.clone(),
                feeds: c.feeds.clone(),
                ai: c.ai.clone(),
                battery: c.battery.clone(),
            },
        }
    }
    fn apply(self, c: &mut Config) {
        c.bar = self.bar;
        c.home = self.home;
        c.weather = self.weather;
        c.search = self.search;
        c.cpu = self.cpu;
        c.gpu = self.gpu;
        c.memory = self.memory;
        c.disk = self.disk;
        c.network = self.network;
        c.alerts = self.alerts;
        c.feeds = self.feeds;
        c.ai = self.ai;
        c.battery = self.battery;
    }
}

/// Saved profiles, and which one each monitor uses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    pub items: BTreeMap<String, Profile>,
    /// Monitor device name -> profile name. Missing means the current settings.
    pub screens: BTreeMap<String, String>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            start_screen: StartScreen::Active,
            alt_tab_screen: AltTabScreen::All,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Gpu, Status, Pill, Apps, Ai],
            shown: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: true,
            start_align: StartAlign::Center,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            tray_pins: vec![],
            tray_order: vec![],
            tray_all: false,
            quick_tray: true,
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, island_media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25, min_height: 160.0 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![], filters: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, opencode: false, sources: vec![], numbers: vec![Number::Fullest], count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
    /// Choose whether a kind of limit stands on the bar.
    pub fn flip(&mut self, n: Number) {
        match self.numbers.iter().position(|x| *x == n) {
            Some(i) => {
                self.numbers.remove(i);
            }
            None => self.numbers.push(n),
        }
        self.numbers.sort_by_key(|x| Number::ALL.iter().position(|y| y == x).unwrap_or(usize::MAX));
    }
    fn clean(&mut self) {
        self.numbers.sort_by_key(|x| Number::ALL.iter().position(|y| y == x).unwrap_or(usize::MAX));
        self.numbers.dedup();
    }
}

/// A single kind in older files, or a list in newer ones.
fn number_list<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Number>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(Number),
        Many(Vec<Number>),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::One(n) => vec![n],
        OneOrMany::Many(v) => v,
    })
}
/// Start fields that older files kept in Bar.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct LegacyStart {
    pub start_pins: Option<Vec<String>>,
    pub start_groups: Vec<StartGroup>,
    pub start_layout: Vec<String>,
}
impl LegacyStart {
    fn any(&self) -> bool {
        self.start_pins.is_some() || !self.start_groups.is_empty() || !self.start_layout.is_empty()
    }
}

impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            start: section(&t, "start"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            cpu: section(&t, "cpu"),
            gpu: section(&t, "gpu"),
            memory: section(&t, "memory"),
            disk: section(&t, "disk"),
            network: section(&t, "network"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            battery: section(&t, "battery"),
            profiles: section(&t, "profiles"),
            lock: section(&t, "lock"),
        };
        // Older files had one flat [cpu] set of switches; each view now has its own.
        if let Some(raw) = t.get("cpu").and_then(|v| v.as_table()) {
            if !raw.contains_key("island") && !raw.contains_key("panel") {
                let flag = |key: &str| raw.get(key).and_then(|v| v.as_bool()).unwrap_or(true);
                let old = CpuView {
                    usage: legacy_meter(true, flag("chart")),
                    temp: legacy_meter(flag("temp"), flag("temp") && flag("temp_chart")),
                    power: legacy_meter(flag("power"), flag("power") && flag("power_chart")),
                    compact: false,
                };
                c.cpu = CpuCfg { island: old.clone(), panel: old };
            }
        }
        // Older files kept the disk and network choices on the bar; each now has its own section.
        let legacy_views = |raw: &toml::Table, disk: &mut DiskCfg, network: &mut NetworkCfg, disk_old: bool, network_old: bool| {
            if disk_old {
                if let Some(show) = raw.get("disk").and_then(|v| v.as_str()) {
                    let active = show == "activity";
                    disk.island.free = if active { MeterShow::Off } else { MeterShow::Number };
                    disk.island.active = if active { MeterShow::Number } else { MeterShow::Off };
                }
                if let Some(flag) = raw.get("disk_compact").and_then(|v| v.as_bool()) {
                    disk.island.compact = flag;
                }
            }
            if network_old {
                if let Some(flag) = raw.get("network_compact").and_then(|v| v.as_bool()) {
                    network.island.compact = flag;
                }
            }
        };
        if let Some(raw) = t.get("bar").and_then(|v| v.as_table()) {
            legacy_views(raw, &mut c.disk, &mut c.network, t.get("disk").is_none(), t.get("network").is_none());
        }
        // Older files kept one Start alignment under [search]; it now lives in each bar/profile.
        let legacy_align = t.get("search").and_then(|s| s.get("start_align")).cloned().and_then(|v| v.try_into::<StartAlign>().ok());
        if let Some(align) = legacy_align {
            let explicit = |value: Option<&toml::Value>| value.and_then(|v| v.get("start_align")).is_some();
            if !explicit(t.get("bar")) {
                c.bar.start_align = align;
            }
            if let Some(items) = t.get("profiles").and_then(|p| p.get("items")).and_then(|v| v.as_table()) {
                for (name, p) in items {
                    if let Some(profile) = c.profiles.items.get_mut(name) {
                        if !explicit(p.get("bar")) {
                            profile.bar.start_align = align;
                        }
                    }
                }
            }
        }
        // Start pins used to live in each bar profile; they are shared by every screen now.
        if t.get("start").is_none() {
            let legacy = |value: Option<&toml::Value>| -> LegacyStart {
                let Some(bar) = value.and_then(|v| v.as_table()) else { return LegacyStart::default() };
                toml::Value::Table(bar.clone()).try_into().unwrap_or_default()
            };
            let mut chosen = legacy(t.get("bar"));
            if !chosen.any() {
                let profiles = t.get("profiles").and_then(|p| p.as_table());
                let items = profiles.and_then(|p| p.get("items")).and_then(|v| v.as_table());
                if let (Some(profiles), Some(items)) = (profiles, items) {
                    let screens = profiles.get("screens").and_then(|v| v.as_table());
                    if let Some(screens) = screens {
                        for name in screens.values().filter_map(|v| v.as_str()) {
                            if !chosen.any() {
                                chosen = legacy(items.get(name).and_then(|p| p.get("bar")));
                            }
                        }
                    }
                    for p in items.values() {
                        if !chosen.any() {
                            chosen = legacy(p.get("bar"));
                        }
                    }
                }
            }
            if chosen.any() {
                c.start = StartCfg { pins: chosen.start_pins, groups: chosen.start_groups, layout: chosen.start_layout };
            }
        }
        // Profiles from before panels and islands were per-screen inherit the current settings.
        {
            let cur = Profile::capture(&c, None);
            if let Some(items) = t.get("profiles").and_then(|p| p.get("items")).and_then(|v| v.as_table()) {
                for (name, raw) in items {
                    let Some(profile) = c.profiles.items.get_mut(name) else { continue };
                    let missing = |key: &str| raw.get(key).is_none();
                    if missing("bar") {
                        profile.bar = cur.bar.clone();
                    }
                    if missing("home") {
                        profile.home = cur.home.clone();
                    }
                    if missing("weather") {
                        profile.weather = cur.weather.clone();
                    }
                    if missing("search") {
                        profile.search = cur.search.clone();
                    }
                    if missing("cpu") {
                        profile.cpu = cur.cpu.clone();
                    }
                    if missing("gpu") {
                        profile.gpu = cur.gpu.clone();
                    }
                    if missing("memory") {
                        profile.memory = cur.memory.clone();
                    }
                    if missing("disk") {
                        profile.disk = cur.disk.clone();
                    }
                    if missing("network") {
                        profile.network = cur.network.clone();
                    }
                    if let Some(raw_bar) = raw.get("bar").and_then(|v| v.as_table()) {
                        legacy_views(raw_bar, &mut profile.disk, &mut profile.network, raw.get("disk").is_none(), raw.get("network").is_none());
                    }
                    if missing("alerts") {
                        profile.alerts = cur.alerts.clone();
                    }
                    if missing("feeds") {
                        profile.feeds = cur.feeds.clone();
                    }
                    if missing("ai") {
                        profile.ai = cur.ai.clone();
                    }
                    if missing("battery") {
                        profile.battery = cur.battery.clone();
                    }
                }
            }
        }
        c.repair();
        c
    }
    /// Give every bar that has never had pins of its own the Windows taskbar's pins once.
    /// Afterwards `Some`, including an empty list, is the user's own choice and is never overwritten.
    pub fn seed_pins(&mut self, taskbar: &[String]) -> bool {
        let mut changed = false;
        let mut seed = |pins: &mut Option<Vec<String>>| {
            if pins.is_none() {
                *pins = Some(taskbar.to_vec());
                changed = true;
            }
        };
        seed(&mut self.bar.pins);
        for p in self.profiles.items.values_mut() {
            seed(&mut p.bar.pins);
        }
        changed
    }
    pub fn repair(&mut self) {
        repair_bar(&mut self.bar);
        repair_home(&mut self.home);
        self.ai.clean();
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        repair_alerts(&mut self.alerts);
        self.lock.absent_secs = self.lock.absent_secs.clamp(5, 600);
        self.lock.idle_secs = self.lock.idle_secs.min(600);
        if self.lock.device.trim().is_empty() {
            self.lock.device.clear();
            self.lock.name.clear();
        }
        let Profiles { items, screens } = &mut self.profiles;
        items.retain(|name, _| !name.trim().is_empty());
        screens.retain(|_, name| items.contains_key(name));
        for p in items.values_mut() {
            repair_bar(&mut p.bar);
            repair_home(&mut p.home);
            p.ai.clean();
            repair_alerts(&mut p.alerts);
        }
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
    /// Save everything a screen uses under `name`; an existing profile is replaced.
    pub fn save_profile_of(&mut self, monitor: &str, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let profile = Profile::capture(self, Some(monitor));
        self.profiles.items.insert(name.to_string(), profile);
        true
    }
    /// Replace an existing profile with everything a screen uses.
    pub fn overwrite_profile_of(&mut self, monitor: &str, name: &str) -> bool {
        if !self.profiles.items.contains_key(name) {
            return false;
        }
        let profile = Profile::capture(self, Some(monitor));
        self.profiles.items.insert(name.to_string(), profile);
        true
    }
    /// Save the current settings under `name`; an existing profile is replaced.
    pub fn save_profile(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let profile = Profile::capture(self, None);
        self.profiles.items.insert(name.to_string(), profile);
        true
    }
    /// Apply a saved profile to the current settings.
    pub fn apply_profile(&mut self, name: &str) -> bool {
        let Some(p) = self.profiles.items.get(name).cloned() else { return false };
        p.apply(self);
        true
    }
    /// Replace an existing profile with the current settings.
    pub fn overwrite_profile(&mut self, name: &str) -> bool {
        if !self.profiles.items.contains_key(name) {
            return false;
        }
        let profile = Profile::capture(self, None);
        self.profiles.items.insert(name.to_string(), profile);
        true
    }
    /// Forget a profile, including every screen that was using it.
    pub fn remove_profile(&mut self, name: &str) -> bool {
        let gone = self.profiles.items.remove(name).is_some();
        self.profiles.screens.retain(|_, n| n != name);
        gone
    }
    /// Give a screen a saved profile, or `None` for the current settings.
    pub fn assign_profile(&mut self, monitor: &str, name: Option<&str>) -> bool {
        match name {
            Some(n) if self.profiles.items.contains_key(n) => {
                self.profiles.screens.insert(monitor.to_string(), n.to_string());
                true
            }
            Some(_) => false,
            None => self.profiles.screens.remove(monitor).is_some(),
        }
    }
    /// The name of the saved profile a screen uses, if it has one.
    pub fn profile_of(&self, monitor: &str) -> Option<&str> {
        let name = self.profiles.screens.get(monitor)?;
        self.profiles.items.contains_key(name).then_some(name.as_str())
    }
}

macro_rules! per_screen {
    ($($get:ident, $get_mut:ident, $field:ident, $ty:ty;)+) => {
        impl Config {
            $(
                pub fn $get<'a>(&'a self, monitor: &str) -> &'a $ty {
                    self.profiles.screens.get(monitor).and_then(|n| self.profiles.items.get(n)).map_or(&self.$field, |p| &p.$field)
                }
                pub fn $get_mut<'a>(&'a mut self, monitor: &str) -> &'a mut $ty {
                    if let Some(name) = self.profiles.screens.get(monitor).cloned() {
                        if self.profiles.items.contains_key(&name) {
                            return &mut self.profiles.items.get_mut(&name).unwrap().$field;
                        }
                    }
                    &mut self.$field
                }
            )+
        }
    };
}

per_screen!(
    bar_for, bar_for_mut, bar, Bar;
    home_for, home_for_mut, home, Home;
    weather_for, weather_for_mut, weather, WeatherCfg;
    search_for, search_for_mut, search, SearchCfg;
    cpu_for, cpu_for_mut, cpu, CpuCfg;
    gpu_for, gpu_for_mut, gpu, GpuCfg;
    memory_for, memory_for_mut, memory, MemoryCfg;
    disk_for, disk_for_mut, disk, DiskCfg;
    network_for, network_for_mut, network, NetworkCfg;
    alerts_for, alerts_for_mut, alerts, Alerts;
    feeds_for, feeds_for_mut, feeds, Feeds;
    ai_for, ai_for_mut, ai, Ai;
    battery_for, battery_for_mut, battery, BatteryCfg;
);

fn repair_bar(bar: &mut Bar) {
    let mut seen = std::collections::HashSet::new();
    bar.order.retain(|i| seen.insert(*i));
    let mut seen = std::collections::HashSet::new();
    bar.hidden_apps.retain(|id| !id.is_empty() && seen.insert(id.clone()));
    // Pinned tray icons only make sense while the System tray island is on the bar.
    if !bar.order.contains(&Island::Tray) {
        bar.tray_pins.clear();
    }
    let mut seen = std::collections::HashSet::new();
    bar.tray_pins.retain(|k| !k.is_empty() && seen.insert(k.clone()));
    let mut seen = std::collections::HashSet::new();
    bar.tray_order.retain(|k| !k.is_empty() && seen.insert(k.clone()));
}
fn repair_home(home: &mut Home) {
    home.focus_minutes = home.focus_minutes.clamp(1, 240);
    home.min_height = if home.min_height.is_finite() { home.min_height.max(80.0) } else { 160.0 };
}
fn repair_alerts(alerts: &mut Alerts) {
    alerts.seconds = alerts.seconds.clamp(2, 60);
    alerts.filters.retain_mut(|f| {
        f.app = f.app.trim().to_string();
        f.title = f.title.trim().to_string();
        f.body = f.body.trim().to_string();
        !f.app.is_empty() || !f.title.is_empty() || !f.body.is_empty()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.profiles.items.insert("Work".into(), Profile { bar: Bar { edge: Edge::Top, ..Bar::default() }, home: Home::default(), ..Profile::default() });
        c.profiles.screens.insert("\\\\.\\DISPLAY1".into(), "Work".into());
        assert!(Config::default().bar.floating_panels);
        c.bar.floating_panels = false;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn start_groups_round_trip() {
        let mut c = Config::default();
        c.start.pins = Some(vec!["notepad".into()]);
        c.start.groups = vec![StartGroup { name: "Work".into(), items: vec!["code".into(), "steam:x".into()] }, StartGroup { name: "Play".into(), items: vec![] }];
        c.start.layout = vec!["group:1".into(), "notepad".into(), "group:0".into()];
        let text = toml::to_string_pretty(&c).unwrap();
        let back = Config::parse(&text);
        assert_eq!(back.start.groups, c.start.groups);
        assert_eq!(back.start.pins, c.start.pins);
        assert_eq!(back.start.layout, c.start.layout);
    }
    #[test]
    fn battery_names_and_icons_round_trip() {
        let mut c = Config::default();
        c.battery.names.insert("logitech:0AC4:FF".into(), "耳機".into());
        c.battery.icons.insert("logitech:0AC4:FF".into(), "headset".into());
        c.battery.icons.insert("rapoo:1".into(), r"C:\icons\mouse.png".into());
        c.battery.hidden.push("tsg:2".into());
        c.battery.all_on_bar = true;
        c.battery.hide_names = true;
        c.battery.compact = true;
        c.battery.show_profile = false;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        assert!(Config::default().battery.show_profile);
    }
    #[test]
    fn start_screen_defaults_to_the_active_window_and_round_trips() {
        let c = Config::default();
        assert_eq!(c.general.start_screen, crate::config::StartScreen::Active);
        assert_eq!(Config::parse("[general]\nstart_screen = \"primary\"\n").general.start_screen, crate::config::StartScreen::Primary);
        assert_eq!(Config::parse("[general]\nstart_screen = \"mouse\"\n").general.start_screen, crate::config::StartScreen::Mouse);
        assert!(toml::to_string_pretty(&c).unwrap().contains("start_screen = \"active\""));
    }
    #[test]
    fn alt_tab_screen_defaults_to_all_and_round_trips() {
        let c = Config::default();
        assert_eq!(c.general.alt_tab_screen, crate::config::AltTabScreen::All);
        assert_eq!(Config::parse("[general]\nalt_tab_screen = \"active\"\n").general.alt_tab_screen, crate::config::AltTabScreen::Active);
        assert_eq!(Config::parse("[general]\nalt_tab_screen = \"mouse\"\n").general.alt_tab_screen, crate::config::AltTabScreen::Mouse);
        assert!(toml::to_string_pretty(&c).unwrap().contains("alt_tab_screen = \"all\""));
    }
    #[test]
    fn start_alignment_is_saved_with_the_profile_and_migrates_the_old_global_value() {
        use crate::config::StartAlign;
        let mut c = Config::default();
        c.bar.start_align = StartAlign::Left;
        assert!(c.save_profile("Left"));
        c.bar.start_align = StartAlign::Center;
        assert!(c.save_profile("Center"));
        assert_eq!(c.profiles.items["Left"].bar.start_align, StartAlign::Left);
        assert_eq!(c.profiles.items["Center"].bar.start_align, StartAlign::Center);
        let old = Config::parse("[search]\nstart_align = \"left\"\n");
        assert_eq!(old.bar.start_align, StartAlign::Left);
        let explicit = Config::parse("[search]\nstart_align = \"left\"\n[bar]\nstart_align = \"center\"\n");
        assert_eq!(explicit.bar.start_align, StartAlign::Center);
        let migrated = Config::parse("[search]\nstart_align = \"left\"\n[profiles.items.Sub.bar]\nedge = \"bottom\"\n");
        assert_eq!(migrated.profiles.items["Sub"].bar.start_align, StartAlign::Left);
    }
    #[test]
    fn home_minimum_height_and_cpu_panel_options_round_trip() {
        let c = Config::default();
        assert_eq!((c.home.min_height, c.home.island_media, c.cpu.island.usage, c.cpu.panel.temp), (160.0, true, MeterShow::Both, MeterShow::Both));
        assert_eq!((c.gpu.island.memory, c.memory.panel.processes), (MeterShow::Number, true));
        let mut c = c;
        c.home.min_height = 240.0;
        c.home.island_media = false;
        c.cpu.island.usage = MeterShow::Number;
        c.cpu.panel.temp = MeterShow::Chart;
        c.gpu.panel.power = MeterShow::Off;
        c.memory.island.total = MeterShow::Number;
        c.memory.island.percent = MeterShow::Chart;
        c.memory.panel.processes = false;
        c.disk.island.active = MeterShow::Both;
        c.network.panel.down = MeterShow::Chart;
        let text = toml::to_string_pretty(&c).unwrap();
        let back = Config::parse(&text);
        assert_eq!(
            (
                back.home.min_height,
                back.home.island_media,
                back.cpu.island.usage,
                back.cpu.panel.temp,
                back.gpu.panel.power,
                back.memory.island.total,
                back.memory.island.percent,
                back.memory.panel.processes,
                back.disk.island.active,
                back.network.panel.down,
            ),
            (240.0, false, MeterShow::Number, MeterShow::Chart, MeterShow::Off, MeterShow::Number, MeterShow::Chart, false, MeterShow::Both, MeterShow::Chart)
        );
        assert_eq!(back.memory.panel.percent, MeterShow::Both);
        assert_eq!(Config::parse("[home]\nmin_height = 9999\n").home.min_height, 9999.0);
        assert_eq!(Config::parse("[home]\nmin_height = 20\n").home.min_height, 80.0);
        assert!(Config::parse("[home]\nmedia = true\n").home.island_media);
        let old = Config::parse("[cpu]\nchart = false\ntemp = false\ntemp_chart = false\npower = false\npower_chart = false\n");
        assert_eq!((old.cpu.island.usage, old.cpu.panel.usage, old.cpu.island.power, old.cpu.panel.power), (MeterShow::Number, MeterShow::Number, MeterShow::Off, MeterShow::Off));
        let old = Config::parse("[cpu.island]\nusage_chart = false\ntemp = true\ntemp_chart = false\npower = true\npower_chart = true\n");
        assert_eq!((old.cpu.island.usage, old.cpu.island.temp, old.cpu.island.power), (MeterShow::Number, MeterShow::Number, MeterShow::Both));
        let old = Config::parse("[gpu.island]\nusage_chart = false\ntemp = false\nmemory = true\npower = false\n[memory.island]\nchart = false\npercent = true\nused = true\ntotal = false\n");
        assert_eq!((old.gpu.island.usage, old.gpu.island.temp, old.gpu.island.memory, old.gpu.island.power), (MeterShow::Number, MeterShow::Off, MeterShow::Number, MeterShow::Off));
        assert_eq!((old.memory.island.percent, old.memory.island.used, old.memory.island.total), (MeterShow::Number, MeterShow::Number, MeterShow::Off));
        let old = Config::parse("[bar]\ndisk = \"activity\"\ndisk_compact = true\nnetwork_compact = true\n");
        assert_eq!((old.disk.island.free, old.disk.island.active, old.disk.island.compact, old.network.island.compact), (MeterShow::Off, MeterShow::Number, true, true));
    }
    #[test]
    fn old_profiles_inherit_new_sections_and_share_start_pins() {
        let old = r#"
[weather]
units = "fahrenheit"
[bar]
start_groups = []
[profiles.items.Main.bar]
edge = "top"
start_pins = ["notepad"]
[[profiles.items.Main.bar.start_groups]]
name = "Work"
items = ["code"]
[profiles.items.Sub.bar]
edge = "bottom"
[profiles.screens]
"\\\\.\\DISPLAY1" = "Main"
"\\\\.\\DISPLAY2" = "Sub"
"#;
        let c = Config::parse(old);
        assert_eq!(c.start.pins.as_deref(), Some(&["notepad".to_string()][..]));
        assert_eq!(c.start.groups.len(), 1);
        assert_eq!(c.weather_for("\\\\.\\DISPLAY2").units, Units::Fahrenheit);
        assert_eq!(c.bar_for("\\\\.\\DISPLAY2").edge, Edge::Bottom);
        let saved = toml::to_string_pretty(&c).unwrap();
        assert!(saved.contains("[start]"));
        assert!(!saved.contains("start_pins"));
    }

    #[test]
    fn profile_sections_are_saved_and_applied_per_screen() {
        let mut c = Config::default();
        c.weather.town = Some(Town { name: "Krakow".into(), region: "PL".into(), lat: 50.0, lon: 20.0 });
        c.cpu.island.usage = MeterShow::Number;
        c.memory.panel.processes = false;
        c.ai.detail = Detail::Names;
        c.battery.hide_names = true;
        c.start.pins = Some(vec!["notepad".into()]);
        assert!(c.save_profile("Main"));
        c.assign_profile("D1", Some("Main"));
        assert!(c.weather_for("D1").town.is_some());
        assert!(c.weather.town.is_some());
        assert!(c.save_profile_of("D1", "Second"));
        assert_eq!(c.profiles.items["Second"].weather.town, c.weather.town);
        c.weather_for_mut("D1").town = None;
        assert!(c.weather_for("D1").town.is_none());
        assert!(c.weather.town.is_some());
        assert_eq!(c.profiles.items["Second"].cpu.island.usage, MeterShow::Number);
        c.cpu_for_mut("D1").island.usage = MeterShow::Both;
        assert_eq!(c.profiles.items["Main"].cpu.island.usage, MeterShow::Both);
        assert_eq!(c.cpu.island.usage, MeterShow::Number);
        assert!(c.apply_profile("Main"));
        assert_eq!(c.cpu.island.usage, MeterShow::Both);
        assert_eq!(c.start.pins, Some(vec!["notepad".into()]));
    }

    #[test]
    fn profiles_save_switch_and_apply_to_a_screen() {
        let mut c = Config::default();
        c.bar.edge = Edge::Top;
        c.home.media = false;
        assert!(c.save_profile(" Work "));
        assert_eq!((c.profiles.items["Work"].bar.edge, c.profiles.items["Work"].home.media), (Edge::Top, false));
        c.bar.edge = Edge::Bottom;
        c.home.media = true;
        assert!(c.assign_profile("\\\\.\\DISPLAY1", Some("Work")));
        assert_eq!((c.bar_for("\\\\.\\DISPLAY1").edge, c.home_for("\\\\.\\DISPLAY1").media), (Edge::Top, false));
        assert!(c.apply_profile("Work"));
        assert_eq!((c.bar.edge, c.home.media), (Edge::Top, false));
        c.bar.edge = Edge::Bottom;
        c.home.media = true;
        c.bar.magnify = false;
        assert!(c.overwrite_profile("Work"));
        assert_eq!((c.profiles.items["Work"].bar.edge, c.profiles.items["Work"].bar.magnify, c.profiles.items["Work"].home.media), (Edge::Bottom, false, true));
        assert!(!c.overwrite_profile("Missing"));
        assert!(c.remove_profile("Work"));
        assert_eq!(c.bar_for("\\\\.\\DISPLAY1").edge, Edge::Bottom);
    }
    #[test]
    fn profile_edits_follow_the_screen() {
        let mut c = Config::default();
        assert!(c.save_profile("Work"));
        assert!(c.assign_profile("\\\\.\\DISPLAY1", Some("Work")));
        c.bar_for_mut("\\\\.\\DISPLAY1").magnify = false;
        c.home_for_mut("\\\\.\\DISPLAY1").media = false;
        assert!(!c.profiles.items["Work"].bar.magnify);
        assert!(!c.profiles.items["Work"].home.media);
        assert!(c.bar.magnify && c.home.media);
        c.bar_for_mut("\\\\.\\DISPLAY2").magnify = false;
        c.home_for_mut("\\\\.\\DISPLAY2").media = false;
        assert!(!c.bar.magnify && !c.home.media);
        assert_eq!(c.profile_of("\\\\.\\DISPLAY1"), Some("Work"));
        assert_eq!(c.profile_of("\\\\.\\DISPLAY2"), None);
        c.profiles.items.get_mut("Work").unwrap().bar.edge = Edge::Top;
        assert!(c.save_profile_of("\\\\.\\DISPLAY1", " Copy "));
        assert_eq!((c.profiles.items["Copy"].bar.edge, c.profiles.items["Copy"].bar.magnify), (Edge::Top, false));
        c.bar_for_mut("\\\\.\\DISPLAY1").labels = false;
        assert!(c.overwrite_profile_of("\\\\.\\DISPLAY1", "Copy"));
        assert!(!c.profiles.items["Copy"].bar.labels);
        assert!(!c.overwrite_profile_of("\\\\.\\DISPLAY1", "Missing"));
        assert!(!c.save_profile_of("\\\\.\\DISPLAY1", " "));
    }
    #[test]
    fn pins_are_seeded_once_and_owned_afterwards() {
        let mut c = Config::default();
        c.profiles.items.insert("A".into(), Profile::default());
        c.profiles.items.get_mut("A").unwrap().bar.pins = Some(vec![]);
        assert!(c.seed_pins(&["p1".into(), "p2".into()]));
        assert_eq!(c.bar.pins, Some(vec!["p1".to_string(), "p2".to_string()]));
        assert_eq!(c.profiles.items["A"].bar.pins, Some(vec![]), "an explicit empty list is already the user's choice");
        assert!(!c.seed_pins(&["other".into()]));
        c.bar.pins = Some(vec![]);
        assert!(!c.seed_pins(&["other".into()]));
        assert_eq!(c.bar.pins, Some(vec![]), "clearing all pins does not bring the taskbar's back");
    }
    #[test]
    fn hidden_apps_are_kept_once() {
        let mut bar = Bar { hidden_apps: vec!["a".into(), "b".into(), "a".into(), "".into()], ..Bar::default() };
        repair_bar(&mut bar);
        assert_eq!(bar.hidden_apps, ["a", "b"]);
    }
    #[test]
    fn tray_pins_belong_to_the_tray_island() {
        let mut c = Config::default();
        c.bar.order.push(Island::Tray);
        c.bar.tray_pins = vec!["a".into(), "a".into(), "".into()];
        c.bar.tray_all = true;
        c.bar.tray_order = vec!["b".into(), "b".into(), "".into()];
        c.repair();
        assert_eq!(c.bar.tray_pins, vec!["a"]);
        assert_eq!(c.bar.tray_order, vec!["b"]);
        assert!(c.bar.tray_all);
        c.bar.order.retain(|i| *i != Island::Tray);
        c.repair();
        assert!(c.bar.tray_pins.is_empty());
        assert!(!c.bar.tray_order.is_empty());
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        assert_eq!(c.bar.order, vec![Island::Cpu]);
        assert!(!c.bar.order.contains(&Island::Pill) && !c.bar.order.contains(&Island::Status));
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn status_and_pill_can_be_switched_off() {
        let mut c = Config::default();
        c.bar.order.retain(|i| !matches!(i, Island::Status | Island::Pill));
        c.repair();
        assert!(!c.bar.order.contains(&Island::Status) && !c.bar.order.contains(&Island::Pill));
        assert!(c.bar.order.contains(&Island::Apps));
    }
    #[test]
    fn apps_can_be_switched_off() {
        let mut c = Config::default();
        c.bar.order.retain(|i| *i != Island::Apps);
        c.repair();
        assert!(!c.bar.order.contains(&Island::Apps));
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn remembers_which_limits_stand_on_the_bar() {
        assert_eq!(Config::default().ai.numbers, [Number::Fullest]);
        assert_eq!(Config::parse("[ai]\nnumber = \"session\"\n").ai.numbers, [Number::Session], "older files still count");
        let mut cfg = Config::parse("[ai]\nnumbers = [\"month\", \"session\", \"month\"]\n");
        assert_eq!(cfg.ai.numbers, [Number::Session, Number::Month]);
        cfg.ai.flip(Number::Session);
        cfg.ai.flip(Number::Fullest);
        assert_eq!(cfg.ai.numbers, [Number::Fullest, Number::Month]);
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn notification_filters_round_trip_and_drop_empty_rules() {
        let mut c = Config::default();
        assert!(c.alerts.filters.is_empty());
        c.alerts.filters.push(NotifyFilter { app: " Discord ".into(), title: String::new(), body: "sale|promo".into() });
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(back.alerts.filters, [NotifyFilter { app: "Discord".into(), title: String::new(), body: "sale|promo".into() }]);
        let c = Config::parse("[alerts]\nfilters = [{ app = \" \", title = \"\", body = \"\" }, { title = \" weekly \" }]\n");
        assert_eq!(c.alerts.filters, [NotifyFilter { app: String::new(), title: "weekly".into(), body: String::new() }]);
    }
    #[test]
    fn dynamic_lock_settings_round_trip_and_repair() {
        let c = Config::parse("[lock]\nenabled = true\ndevice = 'phone-id'\nname = 'Phone'\nabsent_secs = 1\nidle_secs = 900\n");
        assert!(c.lock.enabled);
        assert_eq!((c.lock.device.as_str(), c.lock.name.as_str()), ("phone-id", "Phone"));
        assert_eq!((c.lock.absent_secs, c.lock.idle_secs), (5, 600));
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(back.lock, c.lock);
        let c = Config::parse("[lock]\ndevice = \"  \"\nname = \"Phone\"\n");
        assert!(c.lock.device.is_empty() && c.lock.name.is_empty());
    }
}
