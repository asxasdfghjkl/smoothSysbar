//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AltTabScreen, Config, Edge, Glass, Hide, Island, Lang, MotionSpeed, MotionStyle, Seat, StartScreen, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::lock::Machine;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// The second click of a double click on the dynamic lock island did not come.
    LockClick,
    /// Countdown, pause expiry and idle check for the dynamic lock.
    Lock,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub notes: Sender<notify::Cmd>,
    pub light: Sender<power::Cmd>,
    pub stats: Sender<Option<bool>>,
    pub clips: Sender<()>,
    pub phone: Sender<os::phone::Cmd>,
    pub loader: Loader,
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    visible: bool,
    listening: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// Everything Windows shared, before the filters of the main screen.
    pub notes_all: Vec<notify::Note>,
    /// Older versions of notifications that Windows replaced, newest first.
    pub note_history: HashMap<notify::Key, Vec<notify::Note>>,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// The first click on the dynamic lock island, and what to do if no second follows.
    pub lock_click: Option<(isize, Instant)>,
    /// The device id the phone worker is watching; empty when it need not watch.
    phone_target: String,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The screen the open Alt+Tab belongs to.
    pub switch_at: isize,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// Screen whose profile an icon chooser was opened for.
    pub icon_target: Option<String>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

/// Copies our settings out of the original Smooth's folder once, without removing or reading
/// a plain upstream config. Only files with fork-only sections are taken over.
fn migrate_old_config() {
    let new = file(smooth_core::CONFIG_FILE);
    if new.exists() || std::env::var_os(smooth_core::HOME_VAR).is_some() {
        return;
    }
    let Some(base) = std::env::var_os("LOCALAPPDATA") else { return };
    let old = PathBuf::from(base).join(smooth_core::APP).join("config.toml");
    let Ok(text) = std::fs::read_to_string(&old) else { return };
    if !["[profiles]", "[lock]", "[battery]"].iter().any(|s| text.contains(s)) {
        return;
    }
    let _ = std::fs::copy(&old, &new);
}

/// Every AI source any profile or the current settings ask for, so one poll can serve them all.
fn all_sources_ai(c: &Config) -> smooth_core::config::Ai {
    let mut ai = c.ai.clone();
    for p in c.profiles.items.values() {
        ai.t3 |= p.ai.t3;
        ai.codex |= p.ai.codex;
        ai.opencode |= p.ai.opencode;
        for s in &p.ai.sources {
            if !ai.sources.contains(s) {
                ai.sources.push(s.clone());
            }
        }
    }
    ai
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        migrate_old_config();
        let cfg = Config::load(&file(smooth_core::CONFIG_FILE));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: notify::start(link.post(Msg::Notes)),
            light: power::brightness(link.post(Msg::Screens)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            phone: os::phone::start(link.post(Msg::Phone)),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            game: false,
            visible: true,
            listening: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            notes_all: vec![],
            note_history: HashMap::new(),
            failed: 0,
            tray_click: None,
            lock_click: None,
            phone_target: String::new(),
            starting: vec![],
            switch_all: vec![],
            switch_at: 0,
            pasting: None,
            flight: None,
            shots: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            icon_target: None,
            quit: false,
        };
        a.tidy();
        a.look();
        a.windows();
        a.build()?;
        a.sync_phone();
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        jobs::battery_watch(&a.link);
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    /// Whether anything still needs the phone radio: the lock itself, the island on a bar, or one
    /// of its panels.
    fn phone_wanted(&self) -> bool {
        let panel = self.shown.panel.as_ref().map(|p| &p.what);
        let open = matches!(panel, Some(What::Widget(Island::DynamicLock)) | Some(What::Settings(Page::DynamicLock)));
        let on_bar = self.st.cfg.bar.order.contains(&Island::DynamicLock) || self.st.displays.iter().any(|d| self.st.cfg.bar_for(&d.key).order.contains(&Island::DynamicLock));
        self.st.cfg.lock.enabled || on_bar || open
    }
    /// Tell the phone worker which paired device to watch, or to stop when nothing needs it.
    pub fn sync_phone(&mut self) {
        let target = if self.phone_wanted() { self.st.cfg.lock.device.clone() } else { String::new() };
        if target == self.phone_target {
            return;
        }
        self.phone_target = target.clone();
        let _ = self.to.phone.send(os::phone::Cmd::Watch(target.clone()));
        self.st.phone = os::phone::Status { device: target, state: os::phone::State::NoDevice };
        self.st.lock.unavailable();
        self.dirty |= topic::LOCK;
    }
    fn lock_needs_tick(&self, now: Instant) -> bool {
        self.st.cfg.lock.enabled && self.visible && (self.st.lock.is_paused(now) || self.st.lock.is_lost())
    }
    /// Refresh the lock after something changed, and keep a one-second tick while a countdown or
    /// pause is running.
    pub fn after_lock(&mut self) {
        self.dirty |= topic::LOCK;
        if self.lock_needs_tick(Instant::now()) {
            self.after(Tick::Lock, 1000);
        } else {
            self.cancel(Tick::Lock);
        }
    }
    fn lock_tick(&mut self) {
        let now = Instant::now();
        let cfg = &self.st.cfg.lock;
        let idle_now = if cfg.idle_secs > 0 { util::idle_secs() } else { 0 };
        let lock_now = self.st.lock.tick(now, cfg.absent_secs, cfg.idle_secs, idle_now, self.visible);
        if lock_now {
            util::session::lock();
        }
        self.after_lock();
    }
    /// Turn the dynamic lock on or off, from the island's double click or the panel switch.
    pub fn toggle_dynamic_lock(&mut self) {
        let on = !self.st.cfg.lock.enabled;
        self.set(|c| c.lock.enabled = on);
        let present = match self.st.phone.state {
            os::phone::State::Present => Some(true),
            os::phone::State::Absent => Some(false),
            _ => None,
        };
        self.st.lock.set_enabled(on, Instant::now(), present);
        self.sync_phone();
        self.after_lock();
    }
    /// Choose another paired phone; the new device must be seen before its absence counts.
    pub fn choose_lock_device(&mut self, id: String, name: String) {
        self.set(|c| {
            c.lock.device = id;
            c.lock.name = name;
        });
        let enabled = self.st.cfg.lock.enabled;
        self.st.lock = Machine::new(enabled);
        self.st.phone = os::phone::Status::default();
        self.phone_target.clear();
        self.sync_phone();
        self.after_lock();
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                self.to.loader.load(k);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network);
        let stats =
            widget.is_some_and(|i| measured(&i)) || bar && (self.st.cfg.bar.order.iter().any(&measured) || self.st.displays.iter().any(|d| self.st.cfg.bar_for(&d.key).order.iter().any(&measured)));
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        if dance != self.listening {
            self.listening = dance;
            if dance {
                audio::listen(self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                for s in &self.screens {
                    s.levels(&[0.0; 5], Duration::from_millis(250));
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let top = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(Island::Memory)) => Some(true),
                    Some(What::Widget(Island::Cpu)) => Some(false),
                    _ => None,
                };
                let _ = self.to.stats.send(top);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover(),
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.search_at(self.panel_monitor()).files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                if matches!(self.panel(), Some(What::Quick(Quick::Wifi | Quick::Bluetooth))) {
                    let _ = self.to.net.send(net::Cmd::Scan);
                    self.after(Tick::Rescan, 10_000);
                }
            }
            Tick::Weather => {
                let mut towns: Vec<(String, smooth_core::feeds::Town)> = vec![];
                let mut add = |t: Option<&smooth_core::feeds::Town>| {
                    if let Some(t) = t {
                        let k = t.key();
                        if !towns.iter().any(|(key, _)| *key == k) {
                            towns.push((k, t.clone()));
                        }
                    }
                };
                add(self.st.cfg.weather.town.as_ref());
                for p in self.st.cfg.profiles.items.values() {
                    add(p.weather.town.as_ref());
                }
                if !towns.is_empty() {
                    for (key, t) in towns {
                        jobs::weather(&self.link, key, &t);
                    }
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let mut jobs: Vec<(Option<String>, Vec<String>)> = vec![];
                let cur = self.st.cfg.feeds.calendars.clone();
                if !cur.is_empty() {
                    jobs.push((None, cur));
                }
                for (name, p) in &self.st.cfg.profiles.items {
                    if !p.feeds.calendars.is_empty() {
                        jobs.push((Some(name.clone()), p.feeds.calendars.clone()));
                    }
                }
                if !jobs.is_empty() {
                    for (key, urls) in jobs {
                        jobs::calendars(&self.link, key, urls);
                    }
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                let mut users: Vec<String> = vec![];
                let mut add = |u: &str| {
                    let u = u.trim();
                    if !u.is_empty() && !users.iter().any(|x| x == u) {
                        users.push(u.to_string());
                    }
                };
                add(&self.st.cfg.feeds.github);
                for p in self.st.cfg.profiles.items.values() {
                    add(&p.feeds.github);
                }
                if !users.is_empty() {
                    for u in users {
                        jobs::github(&self.link, &u);
                    }
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                let merged = all_sources_ai(&self.st.cfg);
                jobs::limits(&self.link, &merged);
                let ai_on_bar = self.st.cfg.bar.order.contains(&Island::Ai) || self.st.displays.iter().any(|d| self.st.cfg.bar_for(&d.key).order.contains(&Island::Ai));
                self.after(Tick::Limits, if ai_on_bar { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.alerts_at(self.st.main).agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => self.tray_click = None,
            Tick::LockClick => {
                if let Some((monitor, _)) = self.lock_click.take() {
                    if self.panel() == Some(&What::Widget(Island::DynamicLock)) {
                        self.close(true);
                    } else {
                        self.open(What::Widget(Island::DynamicLock), Some(monitor), None);
                    }
                }
            }
            Tick::Lock => self.lock_tick(),
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // Clicking anywhere else closes what is open; Settings stays until closed by hand.
                if !on && !self.soft && self.shown.panel.is_some() && !matches!(self.panel(), Some(What::Switcher | What::Welcome(_) | What::Settings(_))) {
                    self.close(false);
                } else if !on {
                    self.close_menu();
                }
                if !on && matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                    // What is typed now goes elsewhere.
                    self.set_field(None);
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                if on {
                    self.st.lock.on_unlock();
                    if self.st.phone.state == os::phone::State::Present {
                        self.st.lock.observe(true, Instant::now());
                    }
                } else {
                    self.st.lock.on_locked();
                }
                self.after_lock();
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => self.power(),
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let panel_monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                st.track = t;
                self.dirty |= topic::MEDIA;
            }
            Msg::Levels(v) => {
                st.levels = v;
                for s in self.screens.iter().filter(|s| s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::MicVolume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => self.tray_foreground(false),
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                if let Some(t) = s.temp {
                    st.cpu_temp.push_back(t);
                    while st.cpu_temp.len() > 60 {
                        st.cpu_temp.pop_front();
                    }
                }
                if let Some(p) = s.power {
                    st.cpu_power.push_back(p);
                    while st.cpu_power.len() > 60 {
                        st.cpu_power.pop_front();
                    }
                }
                st.gpu_usage.resize_with(s.gpus.len(), Default::default);
                st.gpu_temp.resize_with(s.gpus.len(), Default::default);
                st.gpu_mem.resize_with(s.gpus.len(), Default::default);
                st.gpu_power.resize_with(s.gpus.len(), Default::default);
                for i in 0..s.gpus.len() {
                    let gpu = &s.gpus[i];
                    let push = |history: &mut std::collections::VecDeque<f32>, value: f32| {
                        history.push_back(value);
                        while history.len() > 60 {
                            history.pop_front();
                        }
                    };
                    push(&mut st.gpu_usage[i], gpu.usage);
                    if let Some(t) = gpu.temp {
                        push(&mut st.gpu_temp[i], t);
                    }
                    if gpu.memory_total > 0 {
                        push(&mut st.gpu_mem[i], gpu.memory_used as f32 / gpu.memory_total as f32);
                    }
                    if let Some(p) = gpu.power {
                        push(&mut st.gpu_power[i], p);
                    }
                }
                st.disk_free.resize_with(s.disks.len(), Default::default);
                st.disk_busy.resize_with(s.disks.len(), Default::default);
                for i in 0..s.disks.len() {
                    let disk = &s.disks[i];
                    if disk.total > 0 {
                        st.disk_free[i].push_back(disk.free as f32 / disk.total as f32);
                        while st.disk_free[i].len() > 60 {
                            st.disk_free[i].pop_front();
                        }
                    }
                    st.disk_busy[i].push_back(disk.busy);
                    while st.disk_busy[i].len() > 60 {
                        st.disk_busy[i].pop_front();
                    }
                }
                if s.mem_total > 0 {
                    st.mem_usage.push_back(s.mem_used as f32 / s.mem_total as f32);
                    while st.mem_usage.len() > 60 {
                        st.mem_usage.pop_front();
                    }
                }
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = crate::views::start::pinned(st, &st.cfg.bar).contains(&id);
                let unpin = |v: &[String]| v.iter().filter(|p| *p != &id).cloned().collect::<Vec<_>>();
                let bar = st.cfg.bar.pins.as_ref().filter(|v| v.contains(&id)).map(|v| unpin(v));
                let bars: Vec<(String, Vec<String>)> = st
                    .cfg
                    .profiles
                    .items
                    .iter()
                    .filter_map(|(name, p)| {
                        let pins = p.bar.pins.as_ref()?;
                        pins.contains(&id).then(|| (name.clone(), unpin(pins)))
                    })
                    .collect();
                if start || bar.is_some() || !bars.is_empty() {
                    let groups = start.then(|| {
                        let mut groups = crate::views::start::groups(st, &st.cfg.bar);
                        for g in &mut groups {
                            g.items.retain(|p| *p != id);
                        }
                        groups
                    });
                    self.set(|c| {
                        if let Some(groups) = groups {
                            crate::views::start::set_groups(&mut c.start, &groups);
                        }
                        if let Some(bar) = bar {
                            c.bar.pins = Some(bar);
                        }
                        for (name, pins) in bars {
                            if let Some(p) = c.profiles.items.get_mut(&name) {
                                p.bar.pins = Some(pins);
                            }
                        }
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                let ids: Vec<String> = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.set(move |c| {
                    c.seed_pins(&ids);
                });
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    let hits: Vec<_> = v.iter().map(|f| crate::search::file_hit(st, f)).collect();
                    st.results.extend(hits);
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(key, w) => match w {
                Some(w) => {
                    st.weather.insert(key, w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(key, v) => {
                match key {
                    Some(name) => {
                        st.events_by.insert(name, v);
                    }
                    None => st.events = v,
                }
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(user, v) => {
                st.github.insert(user, v);
                self.dirty |= topic::GITHUB;
            }
            Msg::BatteryHub(s) => {
                if st.hub != s {
                    st.hub = s;
                    self.dirty |= topic::HUB;
                }
                st.seed_device_drafts(panel_monitor);
            }
            Msg::Phone(s) => {
                // A look at a phone that was chosen a moment ago may still be on its way.
                if s.device == self.phone_target {
                    let now = Instant::now();
                    match &s.state {
                        os::phone::State::Present => self.st.lock.observe(true, now),
                        os::phone::State::Absent => self.st.lock.observe(false, now),
                        os::phone::State::NoDevice | os::phone::State::RadioOff | os::phone::State::Unavailable(_) => self.st.lock.unavailable(),
                    }
                    self.st.phone = s;
                    self.after_lock();
                }
            }
            Msg::PhoneDevices(v) => {
                self.st.phone_devices = v;
                self.st.phone_scanned = true;
                self.dirty |= topic::LOCK;
            }
            Msg::Limits(accounts, found) => {
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => {
                let target = self.icon_target.take();
                if let Some(dev) = id.strip_prefix(DEVICE_ICON) {
                    let dev = dev.to_string();
                    self.set(move |c| match &target {
                        Some(k) => {
                            c.battery_for_mut(k).icons.insert(dev.clone(), path.clone());
                        }
                        None => {
                            c.battery.icons.insert(dev.clone(), path.clone());
                        }
                    });
                } else {
                    self.set(move |c| match &target {
                        Some(k) => {
                            c.bar_for_mut(k).icons.insert(id.clone(), path.clone());
                        }
                        None => {
                            c.bar.icons.insert(id.clone(), path.clone());
                        }
                    });
                }
            }
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set(match cfg.general.language {
            Lang::Auto if sys.chinese => smooth_core::i18n::Language::Zh,
            Lang::Auto | Lang::En => smooth_core::i18n::Language::En,
            Lang::Zh => smooth_core::i18n::Language::Zh,
        });
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 => all,
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        let monitors = self.monitors();
        self.st.displays = monitors.iter().enumerate().map(|(n, m)| Display { id: m.id, key: m.key(), number: n + 1, primary: m.primary }).collect();
        for m in &monitors {
            self.screens.push(Overlay::new(&self.gfx, &self.st, m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = monitors.iter().find(|m| m.primary).map(|m| m.id).unwrap_or(self.st.monitor);
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        self.reserve();
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                self.restyle();
            }
            return;
        }
        self.start_over();
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus) = (Shown::default(), None, None, None);
        self.st.dragging = None;
        self.st.drag_menu = None;
        self.st.drag_at = None;
        self.st.drag_total = None;
        self.st.drag_height = None;
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::ALT_TAB.store(on && g.alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        if on && !self.game && (g.win_key || g.alt_tab || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
            self.st.tray_keys.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let follows = self.st.displays.iter().any(|d| {
            let bar = self.st.cfg.bar_for(&d.key);
            bar.shown && bar.hide == Hide::Covered
        });
        wins::FOLLOW.store(follows, Relaxed);
        let base = self.st.cfg.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            let on = base && {
                let bar = s.bar_for(&self.st);
                bar.shown && bar.reserve_space && bar.hide == Hide::Never
            };
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        let monitor = self.panel_monitor();
        self.st.results = crate::search::refresh(&self.st, monitor, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.start.pins.as_deref().map(mend));
        let bars: Vec<(String, Vec<String>)> = st.cfg.profiles.items.iter().filter_map(|(name, p)| p.bar.pins.as_deref().map(|v| (name.clone(), mend(v)))).collect();
        let groups: Vec<smooth_core::config::StartGroup> = st.cfg.start.groups.iter().map(|g| smooth_core::config::StartGroup { name: g.name.clone(), items: mend(&g.items) }).collect();
        let layout: Vec<String> =
            st.cfg.start.layout.iter().map(|e| if e.starts_with(crate::views::start::GROUP_MARK) { e.clone() } else { mend(std::slice::from_ref(e)).pop().unwrap_or_else(|| e.clone()) }).collect();
        self.set(|c| {
            c.bar.pins = bar;
            for (name, pins) in bars {
                if let Some(p) = c.profiles.items.get_mut(&name) {
                    p.bar.pins = Some(pins);
                }
            }
            c.start.pins = start;
            c.start.groups = groups;
            c.start.layout = layout;
        });
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let displays: Vec<(isize, smooth_core::config::Bar)> = st.displays.iter().map(|d| (d.id, st.cfg.bar_for(&d.key).clone())).collect();
        let default_pins = st.cfg.bar.pins.clone().unwrap_or_default();
        let (tasks, tasks_by_screen) = arrange_tasks(&mut st.order, &default_pins, &displays, &pairs);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        if tasks != st.tasks || tasks_by_screen != st.tasks_by_screen || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks, st.tasks_by_screen) = (list, owner, tasks, tasks_by_screen);
        self.activated();
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; let go of the keys during games.
    pub fn look_around(&mut self) {
        let front = wins::foreground();
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let hide = s.bar_for(&self.st).hide;
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let game = self.st.cfg.games.step_aside && !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                keys::stop();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id);
            self.screens[n].keep_off(&self.st, full);
            let bar = self.st.cfg.bar_for(&self.screens[n].key);
            let (shown, hide) = (bar.shown, bar.hide);
            let s = &self.screens[n];
            let away = full || hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if !shown {
                if self.revealed == Some(id) {
                    self.revealed = None;
                }
            } else if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let everywhere = matches!(self.st.cfg.general.alt_tab_screen, AltTabScreen::All) && self.panel() == Some(&What::Switcher);
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id || everywhere).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let pill = s.bar_for(&self.st).order.contains(&Island::Pill);
            let side = if !shown {
                if panel == Some(true) {
                    Side::Panel
                } else {
                    Side::Gone
                }
            } else {
                Side::of(Scene {
                    away,
                    revealed: self.revealed == Some(id),
                    used: panel == Some(false) && !shot || panel.is_none() && menu,
                    middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                    news: pointed || shot || pill && self.news(full),
                })
            };
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed && shown {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.alerts_at(st.main).seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if s.bar_for(&self.st).edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) {
        let b = power::battery();
        if b != self.st.battery {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open the keyboard-called Start menu on, as chosen in General settings.
    pub fn start_monitor(&self) -> isize {
        let exists = |m: isize| self.screens.iter().any(|s| s.m.id == m);
        match self.st.cfg.general.start_screen {
            StartScreen::Primary => Some(self.st.main).filter(|m| exists(*m)).unwrap_or_else(|| self.here()),
            StartScreen::Active => {
                let active = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map(|w| w.monitor);
                active.filter(|m| exists(*m)).unwrap_or_else(|| self.here())
            }
            StartScreen::Mouse => self.here(),
        }
    }
    /// The screen whose windows Alt+Tab lists; `None` for every screen.
    pub fn switch_scope(&self) -> Option<isize> {
        let exists = |m: isize| self.screens.iter().any(|s| s.m.id == m);
        match self.st.cfg.general.alt_tab_screen {
            AltTabScreen::All => None,
            AltTabScreen::Active => {
                let active = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map(|w| w.monitor);
                Some(active.filter(|m| exists(*m)).unwrap_or_else(|| self.here()))
            }
            AltTabScreen::Mouse => Some(self.here()),
        }
    }
    /// The screen the open Alt+Tab belongs to; with every screen showing it, the active window decides its keys.
    pub fn switch_home(&self, scope: Option<isize>) -> isize {
        scope.unwrap_or_else(|| {
            let exists = |m: isize| self.screens.iter().any(|s| s.m.id == m);
            let active = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map(|w| w.monitor);
            active.filter(|m| exists(*m)).unwrap_or_else(|| self.here())
        })
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }
    /// Stable name of a screen by monitor id, as saved profile assignments use it.
    pub fn screen_key(&self, monitor: isize) -> Option<String> {
        self.st.displays.iter().find(|d| d.id == monitor).map(|d| d.key.clone())
    }
    /// The screen the open panel belongs to, or the last used one.
    pub fn panel_monitor(&self) -> isize {
        self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let floating = self.st.bar_at(monitor).floating_panels;
        let island = match &what {
            What::Widget(i) => *i,
            What::Time | What::Weather | What::Quick(_) => Island::Status,
            What::Start if floating => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !floating || crate::overlay::panel_owner(&what).is_none() {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh || was {
            self.prepare(&what);
        }
        self.sync_phone();
        self.dirty |= topic::VIEW;
        if what != What::Switcher && !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.sync_phone();
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        let watch = matches!(w, What::Quick(Quick::Sound | Quick::Mic));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                let monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
                if self.st.search_at(monitor).recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
                self.st.tab = Tab::Overview;
            }
            What::Time => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                self.st.mode = power::mode();
                self.st.plans = power::plans();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::Battery) => jobs::battery_hub(&self.link, true),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                self.st.settings_tab = SettingsTab::Island;
                let monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
                let key = self.st.display_key(monitor).to_string();
                let c = &self.st.cfg;
                let feeds = c.feeds_for(&key);
                let battery = c.battery_for(&key);
                let min_height = format!("{:.0} px", c.home_for(&key).min_height);
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &feeds.github), (Field::BatteryExe, &battery.exe)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.drafts.insert(Field::HomeMinHeight, TextBox::new(&min_height));
                self.st.drafts.insert(Field::Profile, TextBox::default());
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
                if matches!(w, What::Settings(Page::Battery)) {
                    self.st.seed_device_drafts(monitor);
                    jobs::battery_hub(&self.link, false);
                }
                if matches!(w, What::Settings(Page::DynamicLock)) {
                    self.st.phone_scanned = false;
                    jobs::phone_devices(&self.link);
                }
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        self.st.dragging = None;
        self.st.drag_menu = None;
        self.st.drag_at = None;
        self.st.drag_total = None;
        self.st.drag_height = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        self.sync_phone();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            if matches!(self.st.field, Some(Field::StartGroup(_))) {
                self.set_field(None);
                self.st.drafts.retain(|f, _| !matches!(f, Field::StartGroup(_)));
            }
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                keep_history(&self.notes_all, &v, &mut self.note_history);
                self.notes_all = v;
                self.st.note_open.retain(|k| self.notes_all.iter().any(|n| n.key().as_ref() == Some(k)));
                self.apply_note_filters();
                let muted = self.st.alerts_at(self.st.main).muted.clone();
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    /// Keep the notifications and their older versions that the filters let through.
    fn apply_note_filters(&mut self) {
        let filters = smooth_core::notify_filter::Filters::new(&self.st.alerts_at(self.st.main).filters);
        let hidden = |n: &notify::Note| filters.hits(&n.app, &n.aumid, &n.title, &n.body);
        self.st.notes = self.notes_all.iter().filter(|n| !hidden(n)).cloned().collect();
        self.st.note_history = self
            .note_history
            .iter()
            .filter_map(|(k, versions)| {
                let kept: Vec<_> = versions.iter().filter(|n| !hidden(n)).cloned().collect();
                (!kept.is_empty()).then(|| (k.clone(), kept))
            })
            .collect();
        self.prune_faces();
    }
    /// Forget pictures of notifications that are no longer listed.
    fn prune_faces(&mut self) {
        let notes = &self.st.notes;
        self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
    }
    /// Apply the notification filters after they changed: hidden ones come back or go at once, without a toast.
    pub fn refilter_notes(&mut self) {
        self.apply_note_filters();
        let filters = smooth_core::notify_filter::Filters::new(&self.st.alerts_at(self.st.main).filters);
        if self.st.toast.as_ref().is_some_and(|t| t.note.id != 0 && filters.hits(&t.note.app, &t.note.aumid, &t.note.title, &t.note.body)) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.alerts_at(self.st.main).do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        let filters = smooth_core::notify_filter::Filters::new(&self.st.alerts_at(self.st.main).filters);
        if filters.hits(&n.app, &n.aumid, &n.title, &n.body) {
            return;
        }
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        let alerts = self.st.alerts_at(self.st.main).clone();
        if alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(alerts.seconds as u64);
        if alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note {
            id: 0,
            app: smooth_core::APP.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            link: None,
            tag: String::new(),
            group: String::new(),
        };
        let secs = self.st.alerts_at(self.st.main).seconds as u64;
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(secs), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let keys = v.iter().map(|t| t.key()).collect();
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.st.tray_keys = keys;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.alerts_at(self.st.main).muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None, tag: String::new(), group: String::new() });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let ai = self.st.ai_at(self.st.main).clone();
        let seats = usage::seats(&ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}, {} {}", limit(w.used), tr("resets in"), smooth_core::date::span(w.resets_at - now)))
                    }
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        let alerts_agents = self.st.alerts_at(self.st.main).agents;
        news.retain(|a| a.phase.wanted(alerts_agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::date::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        let keys: Vec<String> = self.st.displays.iter().map(|d| d.key.clone()).collect();
        let edges = was.bar.edge != now.bar.edge || keys.iter().any(|k| was.bar_for(k).edge != now.bar_for(k).edge);
        if was.general.size != now.general.size || edges {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let main_key = self.st.displays.iter().find(|d| d.id == self.st.main).map(|d| d.key.clone()).unwrap_or_default();
        if was.alerts_for(&main_key).filters != now.alerts_for(&main_key).filters {
            self.refilter_notes();
        }
        let g = |c: &Config| {
            let g = &c.general;
            let screens: Vec<(bool, Hide)> = keys
                .iter()
                .map(|k| {
                    let b = c.bar_for(k);
                    (b.reserve_space, b.hide)
                })
                .collect();
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.bar.reserve_space, c.bar.hide, screens)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        let shown_changed = was.bar.shown != now.bar.shown || keys.iter().any(|k| was.bar_for(k).shown != now.bar_for(k).shown);
        if shown_changed {
            self.reserve();
        }
        if !now.alerts_for(&main_key).shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        let weather_all = |c: &Config| {
            let mut v = vec![(String::new(), c.weather.clone())];
            for (n, p) in &c.profiles.items {
                v.push((n.clone(), p.weather.clone()));
            }
            v
        };
        if weather_all(&was) != weather_all(&now) {
            self.st.weather.clear();
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        let cal_all = |c: &Config| {
            let mut v = vec![(String::new(), c.feeds.calendars.clone())];
            for (n, p) in &c.profiles.items {
                v.push((n.clone(), p.feeds.calendars.clone()));
            }
            v
        };
        if cal_all(&was) != cal_all(&now) {
            self.st.events.clear();
            self.st.events_by.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.alerts_for(&main_key).agents != now.alerts_for(&main_key).agents {
            self.after(Tick::Agents, 0);
        }
        if all_sources_ai(&was) != all_sources_ai(&now) {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        let github_all = |c: &Config| {
            let mut v = vec![c.feeds.github.clone()];
            v.extend(c.profiles.items.values().map(|p| p.feeds.github.clone()));
            v.sort();
            v.dedup();
            v
        };
        if github_all(&was) != github_all(&now) {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        let pins_changed = was.bar.pins != now.bar.pins || keys.iter().any(|k| was.bar_for(k).pins != now.bar_for(k).pins);
        let hidden_changed = was.bar.hidden_apps != now.bar.hidden_apps || keys.iter().any(|k| was.bar_for(k).hidden_apps != now.bar_for(k).hidden_apps);
        if pins_changed || hidden_changed {
            self.windows();
        }
        let start_changed = was.start != now.start;
        if pins_changed || start_changed {
            let monitor = self.panel_monitor();
            crate::search::pins_changed(&mut self.st, monitor);
        }
        let style_changed = was.bar.icons != now.bar.icons
            || was.bar.magnify != now.bar.magnify
            || was.bar.icon_size != now.bar.icon_size
            || keys.iter().any(|k| {
                let (a, b) = (was.bar_for(k), now.bar_for(k));
                a.icons != b.icons || a.magnify != b.magnify || a.icon_size != b.icon_size
            });
        if style_changed {
            self.after(Tick::Restyle, 0);
        }
        let hub_on_bar = now.bar.order.contains(&Island::Battery) || keys.iter().any(|k| now.bar_for(k).order.contains(&Island::Battery));
        if hub_on_bar && self.st.hub.is_none() {
            jobs::battery_hub(&self.link, false);
        }
        if was.lock != now.lock {
            self.sync_phone();
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file(smooth_core::CONFIG_FILE)).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.screen_time();
        self.save();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Put notifications that Windows replaced with a newer one of the same group and tag into the
/// history of that group, newest first, and drop groups that are no longer there.
fn keep_history(old: &[notify::Note], now: &[notify::Note], history: &mut HashMap<notify::Key, Vec<notify::Note>>) {
    history.retain(|k, _| now.iter().any(|n| n.key().as_ref() == Some(k)));
    for before in old {
        let Some(k) = before.key() else { continue };
        let Some(after) = now.iter().find(|n| n.key().as_ref() == Some(&k)) else { continue };
        if after != before {
            history.entry(k).or_default().insert(0, before.clone());
        }
    }
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, title: &str, tag: &str, group: &str) -> notify::Note {
        notify::Note { id, app: "App".into(), aumid: "app.exe".into(), title: title.into(), body: String::new(), at: id as i64, face: None, link: None, tag: tag.into(), group: group.into() }
    }

    #[test]
    fn replacements_keep_the_older_versions_newest_first() {
        let mut history = HashMap::new();
        let first = vec![note(1, "one", "t", "g")];
        let second = vec![note(2, "two", "t", "g")];
        let third = vec![note(3, "three", "t", "g")];
        keep_history(&first, &second, &mut history);
        keep_history(&second, &third, &mut history);
        let key = third[0].key().unwrap();
        assert_eq!(history[&key].iter().map(|n| n.id).collect::<Vec<_>>(), [2, 1]);
    }

    #[test]
    fn untagged_ones_stay_separate_and_gone_groups_lose_their_history() {
        let mut history = HashMap::new();
        keep_history(&[note(1, "one", "t", "g")], &[note(2, "two", "t", "g")], &mut history);
        assert_eq!(history.len(), 1);
        keep_history(&[note(2, "two", "t", "g"), note(3, "a", "", "")], &[note(2, "two", "t", "g"), note(4, "b", "", "")], &mut history);
        assert_eq!(history.len(), 1);
        assert!(history.values().flatten().all(|n| n.id != 3));
        keep_history(&[note(2, "two", "t", "g"), note(4, "b", "", "")], &[note(5, "other", "x", "y")], &mut history);
        assert!(history.is_empty());
    }
}
