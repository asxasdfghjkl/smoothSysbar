//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Ai, Alerts, AppsOn, Bar, BatteryCfg, Config, CpuCfg, DiskCfg, Feeds, GpuCfg, Home, Island, MemoryCfg, NetworkCfg, SearchCfg, WeatherCfg};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::lock::Machine;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    /// Time, timer and calendar, above the clock and status island.
    Time,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Wifi,
    Bluetooth,
    Sound,
    Mic,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// A folder pinned to Start.
    StartFolder(String),
    /// The popup of a group of pinned items in Start.
    StartGroup(usize),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    /// The menu of the bar; `Some(island)` when opened on an island.
    Bar(Option<Island>),
    /// The Win+X menu of Windows, opened by right-clicking the Start button.
    WinX,
    Power,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Profiles,
    Look,
    Bar,
    Keys,
    Privacy,
    About,
    /// Settings behind the gear of an island's own panel.
    Home,
    Time,
    Cpu,
    Gpu,
    Memory,
    Disk,
    Network,
    Ai,
    Weather,
    Github,
    Battery,
    DynamicLock,
    Tray,
    Apps,
}
impl Page {
    /// Categories of the settings sidebar. Island settings are opened from their island instead.
    pub const ALL: [Page; 7] = [Page::General, Page::Profiles, Page::Look, Page::Bar, Page::Keys, Page::Privacy, Page::About];
    /// Every page, also the ones reached from islands; used for rendering views.
    pub const EVERY: [Page; 21] = [
        Page::General,
        Page::Profiles,
        Page::Look,
        Page::Bar,
        Page::Home,
        Page::Time,
        Page::Cpu,
        Page::Gpu,
        Page::Memory,
        Page::Disk,
        Page::Network,
        Page::Keys,
        Page::Ai,
        Page::Weather,
        Page::Github,
        Page::Battery,
        Page::DynamicLock,
        Page::Tray,
        Page::Apps,
        Page::Privacy,
        Page::About,
    ];
}

/// The settings page of an island, when it has one of its own.
pub fn island_settings_page(i: Island) -> Option<Page> {
    match i {
        Island::Pill => Some(Page::Home),
        Island::Status => Some(Page::Weather),
        Island::Cpu => Some(Page::Cpu),
        Island::Gpu => Some(Page::Gpu),
        Island::Memory => Some(Page::Memory),
        Island::Disk => Some(Page::Disk),
        Island::Network => Some(Page::Network),
        Island::Ai => Some(Page::Ai),
        Island::Github => Some(Page::Github),
        Island::Battery => Some(Page::Battery),
        Island::DynamicLock => Some(Page::DynamicLock),
        Island::Tray => Some(Page::Tray),
        Island::Apps => Some(Page::Apps),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Overview,
    Stash,
}

/// Which half of an island's settings page is showing: the island or its panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Island,
    Panel,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// Name for saving the current bar and home panel as a profile.
    Profile,
    /// Path to Battery Hub's executable.
    BatteryExe,
    /// Smallest height of the home panel's lists, in interface units.
    HomeMinHeight,
    /// Fields of a new notification filter.
    NotifyFilterApp,
    NotifyFilterTitle,
    NotifyFilterBody,
    /// Custom display name of one Battery Hub device.
    DeviceName(String),
    /// Name of a named group in Start's pinned items.
    StartGroup(usize),
}

/// Prefix for a chosen picture of a Battery Hub device rather than an app.
pub const DEVICE_ICON: &str = "device:";

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    MicVolume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus(i64),
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Switch an island's settings page between the island and its panel.
    SettingsTab(SettingsTab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    /// Add, rename or remove a group of pinned items in Start.
    StartGroupNew,
    StartGroupEdit(usize),
    StartGroupDelete(usize),
    /// Add a notification filter from the three fields.
    AddNotifyFilter,
    NoteOpen(u32),
    /// Open an older version of the notification with this id.
    NoteOpenOld(u32, usize),
    /// Show or hide the older versions of the notification with this id.
    NoteHistory(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Input(String),
    Spatial(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    TrayPin(String, bool),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    /// Run a program with arguments, optionally as administrator.
    Command(String, String, bool),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    /// Ask Battery Hub to poll its devices now.
    BatteryRefresh,
    /// The dynamic lock island: one click opens its panel, two toggle the lock.
    LockClick,
    LockToggle,
    /// Suppress the dynamic lock for this many minutes; `None` resumes now.
    LockPause(Option<u32>),
    /// Choose the paired phone used as the key: Windows device id and shown name.
    LockDevice(String, String),
    /// Look for paired phones again.
    LockDevices,
    Update,
    ApplyProfile(String),
    OverwriteProfile(String),
    DeleteProfile(String),
    /// Monitor key, and the profile name; `None` for the current settings.
    AssignProfile(String, Option<String>),
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screen shown in settings, with a key that survives a restart.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// The monitor id of this run, as views see it.
    pub id: isize,
    pub key: String,
    pub number: usize,
    pub primary: bool,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

/// Arrange the windows for every screen from its own bar's pins and hidden apps. Returns the
/// combined list for window counts, and one list for each screen.
pub fn arrange_tasks(order: &mut Vec<String>, default_pins: &[String], displays: &[(isize, Bar)], pairs: &[(isize, String)]) -> (Vec<Task>, HashMap<isize, Vec<Task>>) {
    let mut all_pins = default_pins.to_vec();
    for (_, bar) in displays {
        for id in bar.pins.as_deref().unwrap_or(&[]) {
            if !all_pins.contains(id) {
                all_pins.push(id.clone());
            }
        }
    }
    let tasks = smooth_core::tasks::arrange(order, &all_pins, pairs, &[]);
    let by_screen = displays
        .iter()
        .map(|(monitor, bar)| {
            let pins = bar.pins.as_deref().unwrap_or(&[]);
            let mut own = order.clone();
            (*monitor, smooth_core::tasks::arrange(&mut own, pins, pairs, &bar.hidden_apps))
        })
        .collect();
    (tasks, by_screen)
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    /// What each screen's bar shows, from its own pins and hidden apps.
    pub tasks_by_screen: HashMap<isize, Vec<Task>>,
    pub order: Vec<String>,
    /// The Windows taskbar's pins as shortcuts, for matching their windows.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub cpu_temp: VecDeque<f32>,
    pub cpu_power: VecDeque<f32>,
    pub mem_usage: VecDeque<f32>,
    /// Usage history of each GPU, in the order NVML reports them.
    pub gpu_usage: Vec<VecDeque<f32>>,
    pub gpu_temp: Vec<VecDeque<f32>>,
    /// Fraction of VRAM used, per GPU.
    pub gpu_mem: Vec<VecDeque<f32>>,
    pub gpu_power: Vec<VecDeque<f32>>,
    /// Fraction of free space and busy time, per disk.
    pub disk_free: Vec<VecDeque<f32>>,
    pub disk_busy: Vec<VecDeque<f32>>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    /// Older versions of notifications that Windows replaced, newest first.
    pub note_history: HashMap<os::notify::Key, Vec<os::notify::Note>>,
    /// Groups whose older versions are shown.
    pub note_open: HashSet<os::notify::Key>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,
    /// Stable keys of `tray` in the same order.
    pub tray_keys: Vec<String>,

    /// Forecasts by `Town::key`.
    pub weather: HashMap<String, Weather>,
    pub towns: Vec<Town>,
    /// Calendar events of the current settings, and of each saved profile that has calendars.
    pub events: Vec<Event>,
    pub events_by: HashMap<String, Vec<Event>>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    /// Battery Hub's devices, once it has answered; `None` when it is not running.
    pub hub: Option<smooth_core::battery::Snapshot>,
    /// Dynamic lock: what the phone radio last said, the paired phones to choose from, and the
    /// arming/countdown/pause state of the lock itself.
    pub phone: os::phone::Status,
    pub phone_devices: Vec<os::phone::Device>,
    pub phone_scanned: bool,
    pub lock: Machine,
    /// Public contributions by GitHub user name.
    pub github: HashMap<String, Vec<(Date, u8, u32)>>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    /// The tab chosen on the settings pages that have an island and a panel side.
    pub settings_tab: SettingsTab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// The pinned item or group card being dragged in Start, if any.
    pub dragging: Option<String>,
    /// Named group whose popup started the drag, when it did not start on Start itself.
    pub drag_menu: Option<usize>,
    /// Pointer in the page of the surface that started the drag.
    pub drag_at: Option<(f32, f32)>,
    /// Height of Start's list to keep while that drag is going on.
    pub drag_total: Option<f32>,
    /// Height of the Start panel itself to keep while dragging.
    pub drag_height: Option<f32>,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    pub displays: Vec<Display>,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        let lock_on = cfg.lock.enabled;
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            tasks_by_screen: HashMap::new(),
            order: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            cpu_temp: Default::default(),
            cpu_power: Default::default(),
            mem_usage: Default::default(),
            gpu_usage: Default::default(),
            gpu_temp: Default::default(),
            gpu_mem: Default::default(),
            gpu_power: Default::default(),
            disk_free: Default::default(),
            disk_busy: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            note_history: HashMap::new(),
            note_open: HashSet::new(),
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            tray_keys: vec![],
            weather: HashMap::new(),
            towns: vec![],
            events: vec![],
            events_by: HashMap::new(),
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            hub: None,
            phone: os::phone::Status::default(),
            phone_devices: vec![],
            phone_scanned: false,
            lock: Machine::new(lock_on),
            github: HashMap::new(),
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Overview,
            settings_tab: SettingsTab::Island,
            day: Date::of(now),
            month: true,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            dragging: None,
            drag_menu: None,
            drag_at: None,
            drag_total: None,
            drag_height: None,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            displays: vec![],
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Make sure every Battery Hub device has a draft for its custom name, keeping what is already typed.
    pub fn seed_device_drafts(&mut self, monitor: isize) {
        let Some(snap) = &self.hub else { return };
        let key = self.display_key(monitor).to_string();
        let names = self.cfg.battery_for(&key).names.clone();
        for d in &snap.devices {
            let field = Field::DeviceName(d.id.clone());
            if let std::collections::btree_map::Entry::Vacant(e) = self.drafts.entry(field) {
                let current = names.get(&d.id).cloned().unwrap_or_default();
                e.insert(TextBox::new(&current));
            }
        }
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// The pins of one screen's bar, as saved in our own config.
    pub fn pins_at(&self, monitor: isize) -> &[String] {
        self.bar_at(monitor).pins.as_deref().unwrap_or(&[])
    }
    /// The bar settings of one screen.
    pub fn bar_at(&self, monitor: isize) -> &Bar {
        self.displays.iter().find(|d| d.id == monitor).map(|d| self.cfg.bar_for(&d.key)).unwrap_or(&self.cfg.bar)
    }
    /// Stable key of a screen, or empty for the current settings.
    pub fn display_key(&self, monitor: isize) -> &str {
        self.displays.iter().find(|d| d.id == monitor).map_or("", |d| d.key.as_str())
    }
    pub fn home_at(&self, monitor: isize) -> &Home {
        self.cfg.home_for(self.display_key(monitor))
    }
    pub fn weather_cfg_at(&self, monitor: isize) -> &WeatherCfg {
        self.cfg.weather_for(self.display_key(monitor))
    }
    pub fn weather_at(&self, monitor: isize) -> Option<&Weather> {
        let town = self.weather_cfg_at(monitor).town.as_ref()?;
        self.weather.get(&town.key())
    }
    pub fn search_at(&self, monitor: isize) -> &SearchCfg {
        self.cfg.search_for(self.display_key(monitor))
    }
    pub fn cpu_at(&self, monitor: isize) -> &CpuCfg {
        self.cfg.cpu_for(self.display_key(monitor))
    }
    pub fn gpu_at(&self, monitor: isize) -> &GpuCfg {
        self.cfg.gpu_for(self.display_key(monitor))
    }
    pub fn memory_at(&self, monitor: isize) -> &MemoryCfg {
        self.cfg.memory_for(self.display_key(monitor))
    }
    pub fn disk_at(&self, monitor: isize) -> &DiskCfg {
        self.cfg.disk_for(self.display_key(monitor))
    }
    pub fn network_at(&self, monitor: isize) -> &NetworkCfg {
        self.cfg.network_for(self.display_key(monitor))
    }
    pub fn alerts_at(&self, monitor: isize) -> &Alerts {
        self.cfg.alerts_for(self.display_key(monitor))
    }
    pub fn feeds_at(&self, monitor: isize) -> &Feeds {
        self.cfg.feeds_for(self.display_key(monitor))
    }
    pub fn ai_at(&self, monitor: isize) -> &Ai {
        self.cfg.ai_for(self.display_key(monitor))
    }
    pub fn battery_at(&self, monitor: isize) -> &BatteryCfg {
        self.cfg.battery_for(self.display_key(monitor))
    }
    /// Events of the profile used by a screen, or the current settings when it has no profile.
    pub fn events_at(&self, monitor: isize) -> &[Event] {
        let key = self.display_key(monitor);
        if key.is_empty() {
            return &self.events;
        }
        match self.cfg.profile_of(key) {
            Some(name) => self.events_by.get(name).map_or(&[], Vec::as_slice),
            None => &self.events,
        }
    }
    pub fn github_at(&self, monitor: isize) -> &[(Date, u8, u32)] {
        let user = &self.feeds_at(monitor).github;
        self.github.get(user).map_or(&[], Vec::as_slice)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = self.bar_at(monitor);
        b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let own = self.wins.iter().filter(|w| w.monitor == monitor).map(|w| w.hwnd).collect::<HashSet<_>>();
        let here = |h| own.contains(&h);
        if let Some(tasks) = self.tasks_by_screen.get(&monitor) {
            return if self.own_only(monitor) { smooth_core::tasks::only(tasks, true, here) } else { tasks.clone() };
        }
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, true, here)
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self, home: &Home) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if home.island_media && self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if home.island_media && self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.alerts_at(self.main).agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events_at(self.main).iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, monitor: isize, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events_at(monitor)
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_screen_follows_its_own_bar_pins_and_hidden_apps() {
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, chinese: false, accent: None };
        let mut st = State::new(Config::default(), look);
        st.main = 1;
        st.displays = vec![Display { id: 1, key: "A".into(), number: 1, primary: true }, Display { id: 2, key: "B".into(), number: 2, primary: false }];
        let bar = |pins: Option<&[&str]>, hidden: &[&str]| Bar {
            apps_on: AppsOn::Own,
            pins: pins.map(|p| p.iter().map(|s| s.to_string()).collect()),
            hidden_apps: hidden.iter().map(|s| s.to_string()).collect(),
            ..Bar::default()
        };
        st.cfg.profiles.items.insert("A".into(), smooth_core::config::Profile { bar: bar(Some(&["mine"]), &["hid"]), ..Default::default() });
        st.cfg.profiles.items.insert("B".into(), smooth_core::config::Profile { bar: bar(None, &[]), ..Default::default() });
        st.cfg.profiles.screens.insert("A".into(), "A".into());
        st.cfg.profiles.screens.insert("B".into(), "B".into());
        for (hwnd, id, monitor) in [(1, "a", 1), (2, "b", 2), (3, "hid", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
        }
        let pairs = [(1, "a".to_string()), (2, "b".to_string()), (3, "hid".to_string())];
        let refresh = |st: &mut State| {
            let displays: Vec<_> = st.displays.iter().map(|d| (d.id, st.cfg.bar_for(&d.key).clone())).collect();
            let default_pins = st.cfg.bar.pins.clone().unwrap_or_default();
            let (tasks, by_screen) = arrange_tasks(&mut st.order, &default_pins, &displays, &pairs);
            (st.tasks, st.tasks_by_screen) = (tasks, by_screen);
        };
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| t.id.clone()).collect::<Vec<_>>().join(" ");
        refresh(&mut st);
        assert_eq!(shown(&st, 1), "mine a", "its own pin and window; hidden app gone; other screen's window left out");
        assert_eq!(shown(&st, 2), "b", "a bar without pins of its own uses only its config; its own window stays");
        st.cfg.profiles.items.get_mut("B").unwrap().bar = bar(Some(&["subpin"]), &[]);
        refresh(&mut st);
        assert_eq!(shown(&st, 2), "subpin b", "a screen's own pin stays on it");
        assert_eq!(shown(&st, 1), "mine a");
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, chinese: false, accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "pin0 a1".into()));
        // With every app on every bar nothing may go missing.
        st.cfg.bar.apps_on = AppsOn::Everywhere;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn the_island_can_hide_playing_media() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, chinese: false, accent: None });
        st.track = Some(os::media::Track {
            app: "a".into(),
            title: "t".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            sources: 1,
        });
        let mut home = Home::default();
        assert_eq!(st.pill(&home), Pill::Media);
        home.island_media = false;
        assert_eq!(st.pill(&home), Pill::Idle);
        st.track.as_mut().unwrap().playing = false;
        assert_eq!(st.pill(&Home::default()), Pill::Media);
        assert_eq!(st.pill(&home), Pill::Idle);
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, chinese: false, accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(1, day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(1, d.add(2)).is_empty());
    }
}
