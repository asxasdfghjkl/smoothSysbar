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
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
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
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, En, Pl, Zh });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });
choice!(
    /// How the Start menu lines up over the Start button.
    StartAlign { Center, Left }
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub cpu: CpuCfg,
    pub gpu: GpuCfg,
    pub memory: MemoryCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub battery: BatteryCfg,
    pub profiles: Profiles,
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
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Named groups of pinned Start items.
    pub start_groups: Vec<StartGroup>,
    /// Order of default pinned items and `group:<index>` cards in Start's pinned grid.
    /// Empty follows the older layout: default items first, then groups.
    pub start_layout: Vec<String>,
    /// Keys of tray icons shown directly on the bar's System tray island.
    pub tray_pins: Vec<String>,
    /// Order of tray icon keys; missing keys follow in the taskbar's order.
    pub tray_order: Vec<String>,
    /// Show a button on the tray island that opens the unpinned icons.
    pub tray_all: bool,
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
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// Smallest height of the to-do and notifications list, in interface units.
    pub min_height: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CpuView {
    pub usage_chart: bool,
    pub temp: bool,
    pub temp_chart: bool,
    pub power: bool,
    pub power_chart: bool,
}
impl Default for CpuView {
    fn default() -> Self {
        Self { usage_chart: true, temp: true, temp_chart: true, power: true, power_chart: true }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CpuCfg {
    pub island: CpuView,
    pub panel: CpuView,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GpuView {
    pub usage_chart: bool,
    pub temp: bool,
    pub memory: bool,
    pub vram: VramShow,
    pub power: bool,
}
impl Default for GpuView {
    fn default() -> Self {
        Self { usage_chart: true, temp: true, memory: true, vram: VramShow::UsedTotal, power: true }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GpuCfg {
    pub island: GpuView,
    pub panel: GpuView,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryIslandView {
    pub chart: bool,
    pub percent: bool,
    pub used: bool,
    pub total: bool,
}
impl Default for MemoryIslandView {
    fn default() -> Self {
        Self { chart: true, percent: true, used: true, total: false }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryPanelView {
    pub chart: bool,
    pub percent: bool,
    pub used: bool,
    pub total: bool,
    pub processes: bool,
}
impl Default for MemoryPanelView {
    fn default() -> Self {
        Self { chart: true, percent: true, used: true, total: true, processes: true }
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
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BatteryCfg {
    /// Ids of devices not shown on the bar or in the panel.
    pub hidden: Vec<String>,
    /// Show every device on the bar, not only the one with the lowest level.
    pub all_on_bar: bool,
    /// Leave device names off the bar, showing only their icon and level.
    pub hide_names: bool,
    /// Battery Hub's executable, for opening it. Empty uses the path Battery Hub saved.
    pub exe: String,
    /// Custom display names by device id; empty or missing uses the name Battery Hub reports.
    pub names: BTreeMap<String, String>,
    /// Icons by device id: a built-in kind (`mouse`, `keyboard`, `headset`, `gamepad`,
    /// `speaker`) or a picture file; missing uses the device's kind.
    pub icons: BTreeMap<String, String>,
}

/// A named snapshot of the bar and the home panel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub bar: Bar,
    pub home: Home,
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
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            start_groups: vec![],
            start_layout: vec![],
            tray_pins: vec![],
            tray_order: vec![],
            tray_all: false,
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25, min_height: 160.0 }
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
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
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
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            cpu: section(&t, "cpu"),
            gpu: section(&t, "gpu"),
            memory: section(&t, "memory"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            battery: section(&t, "battery"),
            profiles: section(&t, "profiles"),
        };
        // Older files had one flat [cpu] set of switches; each view now has its own.
        if let Some(raw) = t.get("cpu").and_then(|v| v.as_table()) {
            if !raw.contains_key("island") && !raw.contains_key("panel") {
                let flag = |key: &str| raw.get(key).and_then(|v| v.as_bool()).unwrap_or(true);
                let old = CpuView { usage_chart: flag("chart"), temp: flag("temp"), temp_chart: flag("temp_chart"), power: flag("power"), power_chart: flag("power_chart") };
                c.cpu = CpuCfg { island: old.clone(), panel: old };
            }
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
        c.repair();
        c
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
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        let Profiles { items, screens } = &mut self.profiles;
        items.retain(|name, _| !name.trim().is_empty());
        screens.retain(|_, name| items.contains_key(name));
        for p in items.values_mut() {
            repair_bar(&mut p.bar);
            repair_home(&mut p.home);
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
    /// The bar for a monitor: its assigned profile, or the current settings.
    pub fn bar_for<'a>(&'a self, monitor: &str) -> &'a Bar {
        self.profiles.screens.get(monitor).and_then(|n| self.profiles.items.get(n)).map_or(&self.bar, |p| &p.bar)
    }
    /// The home panel for a monitor: its assigned profile, or the current settings.
    pub fn home_for<'a>(&'a self, monitor: &str) -> &'a Home {
        self.profiles.screens.get(monitor).and_then(|n| self.profiles.items.get(n)).map_or(&self.home, |p| &p.home)
    }
    /// The bar settings to change for a monitor, editing its assigned profile when it has one.
    pub fn bar_for_mut<'a>(&'a mut self, monitor: &str) -> &'a mut Bar {
        if let Some(name) = self.profiles.screens.get(monitor).cloned() {
            if self.profiles.items.contains_key(&name) {
                return &mut self.profiles.items.get_mut(&name).unwrap().bar;
            }
        }
        &mut self.bar
    }
    /// The home panel settings to change for a monitor, editing its assigned profile when it has one.
    pub fn home_for_mut<'a>(&'a mut self, monitor: &str) -> &'a mut Home {
        if let Some(name) = self.profiles.screens.get(monitor).cloned() {
            if self.profiles.items.contains_key(&name) {
                return &mut self.profiles.items.get_mut(&name).unwrap().home;
            }
        }
        &mut self.home
    }
    /// The name of the saved profile a screen uses, if it has one.
    pub fn profile_of(&self, monitor: &str) -> Option<&str> {
        let name = self.profiles.screens.get(monitor)?;
        self.profiles.items.contains_key(name).then_some(name.as_str())
    }
    /// Save the bar and home panel a screen uses under `name`; an existing profile is replaced.
    pub fn save_profile_of(&mut self, monitor: &str, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let profile = Profile { bar: self.bar_for(monitor).clone(), home: self.home_for(monitor).clone() };
        self.profiles.items.insert(name.to_string(), profile);
        true
    }
    /// Replace an existing profile with the bar and home panel a screen uses.
    pub fn overwrite_profile_of(&mut self, monitor: &str, name: &str) -> bool {
        if !self.profiles.items.contains_key(name) {
            return false;
        }
        let profile = Profile { bar: self.bar_for(monitor).clone(), home: self.home_for(monitor).clone() };
        self.profiles.items.insert(name.to_string(), profile);
        true
    }
    /// Save the current bar and home panel under `name`; an existing profile is replaced.
    pub fn save_profile(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let profile = Profile { bar: self.bar.clone(), home: self.home.clone() };
        self.profiles.items.insert(name.to_string(), profile);
        true
    }
    /// Apply a saved profile's bar and home panel to the current settings.
    pub fn apply_profile(&mut self, name: &str) -> bool {
        let Some(p) = self.profiles.items.get(name).cloned() else { return false };
        self.bar = p.bar;
        self.home = p.home;
        true
    }
    /// Replace an existing profile with the current bar and home panel.
    pub fn overwrite_profile(&mut self, name: &str) -> bool {
        if !self.profiles.items.contains_key(name) {
            return false;
        }
        self.profiles.items.insert(name.to_string(), Profile { bar: self.bar.clone(), home: self.home.clone() });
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
}

fn repair_bar(bar: &mut Bar) {
    let mut seen = std::collections::HashSet::new();
    bar.order.retain(|i| seen.insert(*i));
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
    home.min_height = if home.min_height.is_finite() { home.min_height.clamp(80.0, 320.0) } else { 160.0 };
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
        c.profiles.items.insert("Work".into(), Profile { bar: Bar { edge: Edge::Top, ..Bar::default() }, home: Home::default() });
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
        c.bar.start_pins = Some(vec!["notepad".into()]);
        c.bar.start_groups = vec![StartGroup { name: "Work".into(), items: vec!["code".into(), "steam:x".into()] }, StartGroup { name: "Play".into(), items: vec![] }];
        c.bar.start_layout = vec!["group:1".into(), "notepad".into(), "group:0".into()];
        let text = toml::to_string_pretty(&c).unwrap();
        let back = Config::parse(&text);
        assert_eq!(back.bar.start_groups, c.bar.start_groups);
        assert_eq!(back.bar.start_pins, c.bar.start_pins);
        assert_eq!(back.bar.start_layout, c.bar.start_layout);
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
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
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
        assert_eq!((c.home.min_height, c.cpu.island.usage_chart, c.cpu.panel.temp), (160.0, true, true));
        assert_eq!((c.gpu.island.memory, c.memory.panel.processes), (true, true));
        let mut c = c;
        c.home.min_height = 240.0;
        c.cpu.island.usage_chart = false;
        c.cpu.panel.temp_chart = false;
        c.gpu.panel.power = false;
        c.memory.island.total = true;
        c.memory.island.percent = false;
        c.memory.panel.processes = false;
        let text = toml::to_string_pretty(&c).unwrap();
        let back = Config::parse(&text);
        assert_eq!(
            (back.home.min_height, back.cpu.island.usage_chart, back.cpu.panel.temp_chart, back.gpu.panel.power, back.memory.island.total, back.memory.island.percent, back.memory.panel.processes),
            (240.0, false, false, false, true, false, false)
        );
        assert!(back.memory.panel.percent);
        assert_eq!(Config::parse("[home]\nmin_height = 9999\n").home.min_height, 320.0);
        let old = Config::parse("[cpu]\nchart = false\ntemp = false\ntemp_chart = false\npower = false\npower_chart = false\n");
        assert!(!old.cpu.island.usage_chart && !old.cpu.panel.usage_chart && !old.cpu.island.power_chart && !old.cpu.panel.power_chart);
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
}
