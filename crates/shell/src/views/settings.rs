//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;
const ISLAND_ROW_H: f32 = 44.0;
const ISLAND_PLACEHOLDER: &str = "settings-island-placeholder";
pub const ISLAND_GHOST: &str = "settings-island-ghost";

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Profiles => (g::FOLDER, tr("Profiles")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
        Page::Home => (g::HOME, tr("Home")),
        Page::Time => (g::TIMER, tr("Time")),
        Page::Cpu => (g::CPU, tr("Processor")),
        Page::Gpu => (g::PICTURE, tr("Graphics")),
        Page::Memory => (g::MEMORY, tr("Memory")),
        Page::Disk => (g::DISK, tr("Disks")),
        Page::Network => (g::NETWORK, tr("Network")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Weather => (g::SUN, tr("Weather")),
        Page::Github => (g::CODE, "GitHub"),
        Page::Battery => (g::BATTERY[7], tr("Device battery")),
        Page::DynamicLock => (g::LOCK, tr("Dynamic lock")),
        Page::Tray => (g::APPS, tr("System tray")),
        Page::Apps => (g::APPS, tr("Apps")),
    }
}

/// Settings pages whose rows are split between the island and its panel.
pub fn has_tabs(p: Page) -> bool {
    matches!(p, Page::Home | Page::Cpu | Page::Gpu | Page::Memory | Page::Disk | Page::Network | Page::Ai | Page::Battery | Page::Tray | Page::Apps)
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let monitor = ui.ctx.monitor;
    let badge = ui.st.displays.iter().find(|d| d.id == monitor).map(|d| screen_badge(d.number, ui.st.cfg.profile_of(&d.key).unwrap_or(tr("Current settings"))));
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        let icon = q.cut_left(18.0);
        let col = if on { c.accent } else { c.dim };
        if x == Page::Gpu {
            gpu_icon(ui.p, icon.center(15.0, 15.0), col);
        } else {
            ui.p.icon(gl, icon, 15.0, col);
        }
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    if let Some(label) = badge {
        let w = (ui.p.measure(&label, 12.0, 600) + 24.0).min((head.w * 0.5).max(120.0));
        let r = head.cut_right(w);
        let pill = rect(r.x, r.cy() - 13.0, r.w, 26.0);
        ui.p.fill(pill, 13.0, c.well);
        ui.p.clip(pill.inset(9.0, 0.0));
        ui.center(&label, pill, 12.0, 600, c.dim);
        ui.p.unclip();
        head.cut_right(10.0);
    }
    if !Page::ALL.contains(&p) {
        ui.icon_button(head.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Settings(Page::Bar)));
        head.cut_left(6.0);
    }
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    if has_tabs(p) {
        let tab = ui.st.settings_tab;
        let items = [
            (tr("On the island").to_string(), tab == SettingsTab::Island, Act::SettingsTab(SettingsTab::Island)),
            (tr("In the panel").to_string(), tab == SettingsTab::Panel, Act::SettingsTab(SettingsTab::Panel)),
        ];
        let r = a.cut_top(34.0);
        ui.segments(r, &items);
        a.cut_top(12.0);
    }
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    if let (Some(key), Some((x, y))) = (ui.st.dragging.as_deref(), ui.st.drag_at) {
        if let Some(i) = parse_island_drag_key(key) {
            let on = ui.st.bar_at(monitor).order.contains(&i);
            let gear = island_settings_page(i).is_some();
            ui.out.sprites.push(Sprite {
                key: ISLAND_GHOST.into(),
                r: rect(x - a.w / 2.0, y - ISLAND_ROW_H / 2.0, a.w, ISLAND_ROW_H),
                draw: Drawn::IslandRow { name: island_name(i).into(), on, gear },
                magnify: false,
            });
        }
    }
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let share = if items.len() > 3 { 0.8 } else { 0.62 };
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * share);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn pick_acts(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|(l, _, _)| self.ui.p.measure(l, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 32.0) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// An island's switch, with a gear for its own settings when it has some. The row is a sprite
    /// so other rows glide when it is dragged; while this one is dragged, a placeholder marks
    /// where it will land and the row follows the pointer as `ISLAND_GHOST` on the page above.
    fn island(&mut self, i: Island, on: bool, toggle: Act, page: Option<Page>, draggable: bool) {
        let title = island_name(i);
        let r = self.a.cut_top(50.0).inset(0.0, 3.0);
        if self.dry {
            return;
        }
        let q = r.inset(ROW_PAD, 0.0);
        let key = island_drag_key(i);
        let dragged = self.ui.st.dragging.as_deref() == Some(key.as_str());
        if dragged {
            self.ui.out.sprites.push(Sprite { key: ISLAND_PLACEHOLDER.into(), r, draw: Drawn::Placeholder, magnify: false });
        } else {
            self.ui.out.sprites.push(Sprite { key: key.clone(), r, draw: Drawn::IslandRow { name: title.into(), on, gear: page.is_some() }, magnify: false });
        }
        let ui = &mut *self.ui;
        let ctl = if page.is_some() { 86.0 } else { 44.0 };
        // Only the switch toggles the island; the rest of the row is the drag handle.
        let row = ui.spot(rect(q.x, q.y, (q.w - ctl).max(0.0), q.h), title, 12.0, Act::None);
        row.drag = draggable.then_some(key.clone());
        if let Some(p) = page {
            let gear = rect(q.right() - 80.0, q.cy() - 17.0, 34.0, 34.0);
            let g = ui.spot(gear, tr("Settings"), 17.0, Act::Open(What::Settings(p)));
            g.tip = Some(title.into());
        }
        let toggle_r = rect(q.right() - 44.0, q.y, 44.0, q.h);
        let s = ui.spot(toggle_r, title, 12.0, toggle);
        s.role = Role::Toggle(on);
    }
    fn buttons(&mut self, title: &str, sub: &str, items: &[(&str, Act)]) {
        let widths: Vec<f32> = items.iter().map(|(l, _)| self.ui.p.measure(l, 13.0, 600) + 32.0).collect();
        let total = widths.iter().sum::<f32>() + 8.0 * items.len().saturating_sub(1) as f32;
        let Some(q) = self.row(title, sub, total) else { return };
        let mut x = q.right();
        for ((label, act), w) in items.iter().zip(widths).rev() {
            x -= w;
            self.ui.button(rect(x, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, (*act).clone());
            x -= 8.0;
        }
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

macro_rules! picks_bar {
    ($key:expr, $cur:expr, $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, { let k = $key.clone(); Rc::new(move |c: &mut Config| c.bar_for_mut(&k).$b = $val) as Change }),)+]
    };
}

macro_rules! picks_home {
    ($key:expr, $cur:expr, $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, { let k = $key.clone(); Rc::new(move |c: &mut Config| c.home_for_mut(&k).$b = $val) as Change }),)+]
    };
}

/// Change the bar of the screen whose stable key this is, or the current settings when it has no profile.
fn bar_act(screen: &str, f: impl Fn(&mut Bar) + 'static) -> Act {
    let k = screen.to_string();
    Act::Set(Rc::new(move |c: &mut Config| f(c.bar_for_mut(&k))))
}

/// Change the home panel of the screen whose stable key this is, or the current settings when it has no profile.
fn home_act(screen: &str, f: impl Fn(&mut Home) + 'static) -> Act {
    let k = screen.to_string();
    Act::Set(Rc::new(move |c: &mut Config| f(c.home_for_mut(&k))))
}

macro_rules! section_act {
    ($name:ident, $get:ident, $ty:ty) => {
        fn $name(screen: &str, f: impl Fn(&mut $ty) + 'static) -> Act {
            let k = screen.to_string();
            Act::Set(Rc::new(move |c: &mut Config| f(c.$get(&k))))
        }
    };
}
section_act!(search_act, search_for_mut, SearchCfg);
section_act!(cpu_act, cpu_for_mut, CpuCfg);
section_act!(gpu_act, gpu_for_mut, GpuCfg);
section_act!(memory_act, memory_for_mut, MemoryCfg);
section_act!(disk_act, disk_for_mut, DiskCfg);
section_act!(network_act, network_for_mut, NetworkCfg);
section_act!(alerts_act, alerts_for_mut, Alerts);
section_act!(ai_act, ai_for_mut, Ai);
section_act!(battery_act, battery_for_mut, BatteryCfg);

macro_rules! picks_sec {
    ($key:expr, $cur:expr, $get:ident, $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, { let k = $key.clone(); Rc::new(move |c: &mut Config| c.$get(&k).$b = $val) as Change }),)+]
    };
}

type MeterSetter = Rc<dyn Fn(&mut Config, &str, MeterShow)>;
/// The four ways one resource value can be shown.
fn meter_picks(screen: &str, cur: MeterShow, set: impl Fn(&mut Config, &str, MeterShow) + 'static) -> Vec<(&'static str, bool, Change)> {
    let set: MeterSetter = Rc::new(set);
    let pick = |label: &'static str, value: MeterShow| {
        let k = screen.to_string();
        let f = set.clone();
        (label, cur == value, Rc::new(move |c: &mut Config| f(c, &k, value)) as Change)
    };
    vec![pick(tr("Off"), MeterShow::Off), pick(tr("Number"), MeterShow::Number), pick(tr("Chart"), MeterShow::Chart), pick(tr("Number+chart"), MeterShow::Both)]
}

fn screen_badge(number: usize, name: &str) -> String {
    tr("Screen {} · Profile: {}").replacen("{}", &number.to_string(), 1).replacen("{}", name, 1)
}

/// Islands as the list shows them: the ones on the bar in their actual order, then the off ones.
fn island_order(order: &[Island]) -> Vec<Island> {
    let mut out = Vec::with_capacity(Island::ALL.len());
    for i in order {
        if Island::ALL.contains(i) && !out.contains(i) {
            out.push(*i);
        }
    }
    for i in Island::ALL.iter().copied() {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

pub const ISLAND_DRAG: &str = "island:";

pub fn island_drag_key(i: Island) -> String {
    format!("{ISLAND_DRAG}{i:?}")
}

pub fn parse_island_drag_key(key: &str) -> Option<Island> {
    let name = key.strip_prefix(ISLAND_DRAG)?;
    Island::ALL.iter().copied().find(|i| format!("{i:?}") == name)
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Pill => tr("Home"),
        Island::Tray => tr("System tray"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => tr("Graphics"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Battery => tr("Device battery"),
        Island::DynamicLock => tr("Dynamic lock"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let monitor = l.ui.ctx.monitor;
    let display = st.displays.iter().find(|d| d.id == monitor);
    let screen = display.map(|d| d.key.clone()).unwrap_or_default();
    let island = !has_tabs(p) || st.settings_tab == SettingsTab::Island;
    let panel = !has_tabs(p) || st.settings_tab == SettingsTab::Panel;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; tr("Automatic") => Lang::Auto, "English" => Lang::En, "繁體中文" => Lang::Zh));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.pick(
                tr("Win key opens Start on"),
                tr("With more than one screen"),
                picks!(cfg.general.start_screen, general.start_screen; tr("Main screen only") => StartScreen::Primary, tr("Active (focused)") => StartScreen::Active, tr("Mouse pointer") => StartScreen::Mouse),
            );
            l.pick(
                tr("Alt+Tab screen"),
                tr("Windows shown and where the switcher appears"),
                picks!(cfg.general.alt_tab_screen, general.alt_tab_screen; tr("All screens") => AltTabScreen::All, tr("Active (focused)") => AltTabScreen::Active, tr("Mouse pointer") => AltTabScreen::Mouse),
            );
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Profiles => {
            l.section(tr("Save current settings"));
            l.field(tr("Profile name"), "", Field::Profile, tr("Profile name"));
            l.note(tr("Saves this screen's settings as a profile. A profile with the same name is replaced."));
            l.button(tr("Save profile"), "", tr("Save"), Act::Submit(Field::Profile));
            l.section(tr("Saved profiles"));
            if cfg.profiles.items.is_empty() {
                l.note(tr("No saved profiles yet"));
            }
            for (name, p) in &cfg.profiles.items {
                let edge = match p.bar.edge {
                    Edge::Bottom => tr("Bottom"),
                    Edge::Top => tr("Top"),
                };
                let sub = format!("{} · {}", edge, plural(p.bar.order.len() as u64, "island", "islands", "個島嶼"));
                l.buttons(name, &sub, &[(tr("Apply"), Act::ApplyProfile(name.clone())), (tr("Overwrite"), Act::OverwriteProfile(name.clone())), (tr("Delete"), Act::DeleteProfile(name.clone()))]);
            }
            l.section(tr("Per-screen profiles"));
            l.note(tr("Each screen can use the current settings or a saved profile's settings."));
            l.note(tr("Changes to this screen's settings apply at once and are saved to the profile used by this screen."));
            for d in &st.displays {
                let here = if d.id == monitor { format!(" · {}", tr("This screen")) } else { String::new() };
                let title = format!("{} {}{}{}", tr("Screen"), d.number, if d.primary { format!(" · {}", tr("Main screen")) } else { String::new() }, here);
                let assigned = cfg.profiles.screens.get(&d.key);
                let mut items = vec![(tr("Current settings").to_string(), assigned.is_none(), Act::AssignProfile(d.key.clone(), None))];
                for name in cfg.profiles.items.keys() {
                    items.push((name.clone(), assigned == Some(name), Act::AssignProfile(d.key.clone(), Some(name.clone()))));
                }
                l.pick_acts(&title, "", &items);
            }
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            let bar = display.map_or(&cfg.bar, |d| cfg.bar_for(&d.key));
            l.section(tr("Position"));
            l.switch(tr("Show toolbar"), "", bar.shown, bar_act(&screen, |b| b.shown ^= true));
            l.pick(tr("Place on the screen"), "", picks_bar!(screen, bar.edge, edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.switch(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), bar.floating_panels, bar_act(&screen, |b| b.floating_panels ^= true));
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks_bar!(screen, bar.hide, hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match bar.hide {
                Hide::Never => l.switch(tr("Keep space for the bar"), tr("Maximised windows end above it"), bar.reserve_space, bar_act(&screen, |b| b.reserve_space ^= true)),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands in the list to arrange them."));
            let islands = island_order(&bar.order);
            for i in islands {
                let on = bar.order.contains(&i);
                let page = island_settings_page(i);
                let act = bar_act(&screen, move |b| if on { b.order.retain(|x| *x != i) } else { b.order.push(i) });
                l.island(i, on, act, page, on);
            }
            l.section(tr("Per-screen profiles"));
            l.button(tr("Per-screen profiles"), tr("Each screen can use the current settings or a saved profile's settings."), tr("Profiles"), Act::Open(What::Settings(Page::Profiles)));
        }
        Page::Apps => {
            let bar = display.map_or(&cfg.bar, |d| cfg.bar_for(&d.key));
            if island {
                l.section(tr("Apps"));
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks_bar!(screen, bar.apps_on, apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
                l.switch(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), bar.middle_click_closes, bar_act(&screen, |b| b.middle_click_closes ^= true));
                if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                    let size = bar.icon_size;
                    let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                    let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                    l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                    let color = l.ui.c.text;
                    l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, 40.0), 12.5, 400, color);
                }
                l.switch(tr("Magnify icons"), "", bar.magnify, bar_act(&screen, |b| b.magnify ^= true));
                l.switch(tr("Show names while pointing"), "", bar.labels, bar_act(&screen, |b| b.labels ^= true));
                for id in &bar.hidden_apps {
                    let k = id.clone();
                    let s = screen.clone();
                    l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar_for_mut(&s).hidden_apps.retain(|x| *x != k))));
                }
            }
            if panel {
                l.section(tr("Start"));
                l.pick(
                    tr("Alignment"),
                    tr("Saved with this screen's profile"),
                    picks_bar!(screen, bar.start_align, start_align; tr("Centered") => StartAlign::Center, tr("Left aligned to Start") => StartAlign::Left),
                );
                l.note(tr("Start settings are saved with this screen's profile; pinned items and groups are shared by every screen."));
                let search = cfg.search_for(&screen);
                l.switch(tr("Show recent files"), "", search.recent, search_act(&screen, |s| s.recent ^= true));
                l.switch(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), search.all_apps, search_act(&screen, |s| s.all_apps ^= true));
                l.section(tr("Search"));
                l.pick(
                    tr("Search the web with"),
                    "",
                    picks_sec!(&screen, search.engine, search_for_mut, engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
                );
                l.switch(tr("Find files"), tr("Uses the index Windows already keeps"), search.files, search_act(&screen, |s| s.files ^= true));
                l.section(tr("Good to know"));
                l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
            }
        }
        Page::Home => {
            let home = display.map_or(&cfg.home, |d| cfg.home_for(&d.key));
            if island {
                l.switch(tr("Show playing media"), "", home.island_media, home_act(&screen, |h| h.island_media ^= true));
            }
            if panel {
                l.section(tr("Home panel"));
                l.switch(tr("Music"), "", home.media, home_act(&screen, |h| h.media ^= true));
                l.switch(tr("Stash"), tr("Remembers what you copied"), home.stash, home_act(&screen, |h| h.stash ^= true));
                l.switch(tr("To do"), "", home.todo, home_act(&screen, |h| h.todo ^= true));
                l.switch(tr("Notifications"), "", home.notifications, home_act(&screen, |h| h.notifications ^= true));
                l.field(tr("Minimum height"), tr("Keeps the list tall enough when it is empty"), Field::HomeMinHeight, "160 px");
                l.section(tr("Notifications"));
                let alerts = cfg.alerts_for(&screen);
                l.switch(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), alerts.do_not_disturb, alerts_act(&screen, |a| a.do_not_disturb ^= true));
                l.switch(tr("Show in the pill"), "", alerts.in_pill, alerts_act(&screen, |a| a.in_pill ^= true));
                l.pick(tr("For how long"), "", picks_sec!(&screen, alerts.seconds, alerts_for_mut, seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20));
                l.switch(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), alerts.codes, alerts_act(&screen, |a| a.codes ^= true));
                l.switch(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), alerts.shots, alerts_act(&screen, |a| a.shots ^= true));
                l.section("T3 Code");
                l.pick(
                    tr("Agents"),
                    if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                    picks_sec!(&screen, alerts.agents, alerts_for_mut, agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
                );
                l.section(tr("From other programs"));
                for id in &alerts.muted {
                    let k = id.clone();
                    let sk = screen.clone();
                    l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts_for_mut(&sk).muted.retain(|x| *x != k))));
                }
                l.section(tr("Filter out notifications"));
                l.note(tr("A notification is hidden when it matches every filled field; expressions ignore case."));
                for (i, f) in alerts.filters.iter().enumerate() {
                    let mut parts = vec![];
                    if !f.app.is_empty() {
                        parts.push(format!("{}: {}", tr("App"), f.app));
                    }
                    if !f.title.is_empty() {
                        parts.push(format!("{}: {}", tr("Title"), f.title));
                    }
                    if !f.body.is_empty() {
                        parts.push(format!("{}: {}", tr("Text"), f.body));
                    }
                    let sk = screen.clone();
                    l.button(
                        &parts.join(" · "),
                        tr("Filter rule"),
                        tr("Remove"),
                        Act::Set(Rc::new(move |c| {
                            let list = &mut c.alerts_for_mut(&sk).filters;
                            if i < list.len() {
                                list.remove(i);
                            }
                        })),
                    );
                }
                l.field(tr("App"), tr("Name or id; empty matches all"), Field::NotifyFilterApp, "Discord");
                l.field(tr("Title"), tr("Empty matches all"), Field::NotifyFilterTitle, "Weekly.*");
                l.field(tr("Text"), tr("Empty matches all"), Field::NotifyFilterBody, "sale|promo");
                l.button(tr("Add filter"), tr("Hides matching notifications"), tr("Add"), Act::AddNotifyFilter);
                if st.notes_denied {
                    l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
                }
                l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            }
        }
        Page::Time => {
            let home = display.map_or(&cfg.home, |d| cfg.home_for(&d.key));
            l.section(tr("Timer"));
            l.switch(tr("Timer and focus"), "", home.timer, home_act(&screen, |h| h.timer ^= true));
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks_home!(screen, home.focus_minutes, focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            l.section(tr("Calendar"));
            l.switch(tr("Calendar"), "", home.calendar, home_act(&screen, |h| h.calendar ^= true));
            l.section(tr("Calendars"));
            let feeds = cfg.feeds_for(&screen);
            for (i, u) in feeds.calendars.iter().enumerate() {
                let sk = screen.clone();
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        let feeds = c.feeds_for_mut(&sk);
                        if i < feeds.calendars.len() {
                            feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address, or a public Google Calendar link or ID"), Field::Calendar, "https://… or Google Calendar ID");
        }
        Page::Cpu => {
            l.section(tr("Processor"));
            let cpu = cfg.cpu_for(&screen);
            if island {
                l.switch(tr("Compact two lines"), tr("Smaller text in two lines; charts half as wide"), cpu.island.compact, cpu_act(&screen, |c| c.island.compact ^= true));
                l.pick(tr("Usage"), "", &meter_picks(&screen, cpu.island.usage, |c, k, v| c.cpu_for_mut(k).island.usage = v));
                l.pick(tr("Temperature"), "", &meter_picks(&screen, cpu.island.temp, |c, k, v| c.cpu_for_mut(k).island.temp = v));
                l.pick(tr("Power draw"), "", &meter_picks(&screen, cpu.island.power, |c, k, v| c.cpu_for_mut(k).island.power = v));
                l.note(tr("Temperature and power appear when Windows exposes the sensors."));
            }
            if panel {
                l.pick(tr("Usage"), "", &meter_picks(&screen, cpu.panel.usage, |c, k, v| c.cpu_for_mut(k).panel.usage = v));
                l.pick(tr("Temperature"), "", &meter_picks(&screen, cpu.panel.temp, |c, k, v| c.cpu_for_mut(k).panel.temp = v));
                l.pick(tr("Power draw"), "", &meter_picks(&screen, cpu.panel.power, |c, k, v| c.cpu_for_mut(k).panel.power = v));
                l.note(tr("Temperature and power appear when Windows exposes the sensors."));
            }
        }
        Page::Gpu => {
            l.section(tr("Graphics"));
            let gpu = cfg.gpu_for(&screen);
            if island {
                l.switch(tr("Compact two lines"), tr("Smaller text in two lines; charts half as wide"), gpu.island.compact, gpu_act(&screen, |g| g.island.compact ^= true));
                l.pick(tr("Usage"), "", &meter_picks(&screen, gpu.island.usage, |c, k, v| c.gpu_for_mut(k).island.usage = v));
                l.pick(tr("Temperature"), "", &meter_picks(&screen, gpu.island.temp, |c, k, v| c.gpu_for_mut(k).island.temp = v));
                l.pick(tr("Memory"), "", &meter_picks(&screen, gpu.island.memory, |c, k, v| c.gpu_for_mut(k).island.memory = v));
                l.pick(
                    tr("VRAM"),
                    "",
                    &[
                        (tr("Used"), gpu.island.vram == VramShow::Used, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.gpu_for_mut(&k).island.vram = VramShow::Used) as Change
                        }),
                        (tr("Total"), gpu.island.vram == VramShow::Total, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.gpu_for_mut(&k).island.vram = VramShow::Total)
                        }),
                        (tr("Used / Total"), gpu.island.vram == VramShow::UsedTotal, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.gpu_for_mut(&k).island.vram = VramShow::UsedTotal)
                        }),
                    ],
                );
                l.pick(tr("Power draw"), "", &meter_picks(&screen, gpu.island.power, |c, k, v| c.gpu_for_mut(k).island.power = v));
                l.note(tr("An NVIDIA GPU with NVML is needed"));
            }
            if panel {
                l.pick(tr("Usage"), "", &meter_picks(&screen, gpu.panel.usage, |c, k, v| c.gpu_for_mut(k).panel.usage = v));
                l.pick(tr("Temperature"), "", &meter_picks(&screen, gpu.panel.temp, |c, k, v| c.gpu_for_mut(k).panel.temp = v));
                l.pick(tr("Memory"), "", &meter_picks(&screen, gpu.panel.memory, |c, k, v| c.gpu_for_mut(k).panel.memory = v));
                l.pick(
                    tr("VRAM"),
                    "",
                    &[
                        (tr("Used"), gpu.panel.vram == VramShow::Used, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.gpu_for_mut(&k).panel.vram = VramShow::Used) as Change
                        }),
                        (tr("Total"), gpu.panel.vram == VramShow::Total, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.gpu_for_mut(&k).panel.vram = VramShow::Total)
                        }),
                        (tr("Used / Total"), gpu.panel.vram == VramShow::UsedTotal, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.gpu_for_mut(&k).panel.vram = VramShow::UsedTotal)
                        }),
                    ],
                );
                l.pick(tr("Power draw"), "", &meter_picks(&screen, gpu.panel.power, |c, k, v| c.gpu_for_mut(k).panel.power = v));
                l.note(tr("An NVIDIA GPU with NVML is needed"));
            }
        }
        Page::Memory => {
            l.section(tr("Memory"));
            let memory = cfg.memory_for(&screen);
            if island {
                l.switch(tr("Compact two lines"), tr("Smaller text in two lines; charts half as wide"), memory.island.compact, memory_act(&screen, |m| m.island.compact ^= true));
                l.pick(tr("Percentage"), "", &meter_picks(&screen, memory.island.percent, |c, k, v| c.memory_for_mut(k).island.percent = v));
                l.pick(tr("Used memory"), "", &meter_picks(&screen, memory.island.used, |c, k, v| c.memory_for_mut(k).island.used = v));
                l.pick(tr("Total memory"), "", &meter_picks(&screen, memory.island.total, |c, k, v| c.memory_for_mut(k).island.total = v));
            }
            if panel {
                l.pick(tr("Percentage"), "", &meter_picks(&screen, memory.panel.percent, |c, k, v| c.memory_for_mut(k).panel.percent = v));
                l.pick(tr("Used memory"), "", &meter_picks(&screen, memory.panel.used, |c, k, v| c.memory_for_mut(k).panel.used = v));
                l.pick(tr("Total memory"), "", &meter_picks(&screen, memory.panel.total, |c, k, v| c.memory_for_mut(k).panel.total = v));
                l.switch(tr("Show top processes"), "", memory.panel.processes, memory_act(&screen, |m| m.panel.processes ^= true));
            }
        }
        Page::Disk => {
            l.section(tr("Disks"));
            let disk = cfg.disk_for(&screen);
            if island {
                l.switch(tr("Compact disk island"), tr("Smaller text in two lines; charts half as wide"), disk.island.compact, disk_act(&screen, |d| d.island.compact ^= true));
                l.pick(tr("Free space"), "", &meter_picks(&screen, disk.island.free, |c, k, v| c.disk_for_mut(k).island.free = v));
                l.pick(tr("Activity"), "", &meter_picks(&screen, disk.island.active, |c, k, v| c.disk_for_mut(k).island.active = v));
            }
            if panel {
                l.pick(tr("Free space"), "", &meter_picks(&screen, disk.panel.free, |c, k, v| c.disk_for_mut(k).panel.free = v));
                l.pick(tr("Activity"), "", &meter_picks(&screen, disk.panel.active, |c, k, v| c.disk_for_mut(k).panel.active = v));
            }
        }
        Page::Network => {
            l.section(tr("Network"));
            let network = cfg.network_for(&screen);
            if island {
                l.switch(tr("Compact network island"), tr("Smaller text in two lines; charts half as wide"), network.island.compact, network_act(&screen, |n| n.island.compact ^= true));
                l.pick(tr("Upload"), "", &meter_picks(&screen, network.island.up, |c, k, v| c.network_for_mut(k).island.up = v));
                l.pick(tr("Download"), "", &meter_picks(&screen, network.island.down, |c, k, v| c.network_for_mut(k).island.down = v));
            }
            if panel {
                l.pick(tr("Upload"), "", &meter_picks(&screen, network.panel.up, |c, k, v| c.network_for_mut(k).panel.up = v));
                l.pick(tr("Download"), "", &meter_picks(&screen, network.panel.down, |c, k, v| c.network_for_mut(k).panel.down = v));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S, Win+X"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound: output, microphone and per-app volume")),
                ("Win + S / Q", tr("Start and search")),
                ("Ctrl + Esc", tr("Start menu")),
                ("Alt + Tab", tr("Switch windows")),
                ("Alt + Shift + Tab", tr("Switch windows backwards")),
                ("Volume keys", tr("Volume up, down and mute")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            let ai = cfg.ai_for(&screen);
            if island {
                l.section(tr("On the bar"));
                l.pick(
                    tr("How much to show"),
                    tr("A click always shows everything"),
                    picks_sec!(&screen, ai.detail, ai_for_mut, detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names, tr("Labels") => Detail::Labels),
                );
                l.pick(tr("Numbers and rings show"), "", picks_sec!(&screen, ai.count, ai_for_mut, count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
                l.section(tr("Which limits"));
                l.switch(tr("The most used"), "", ai.numbers.contains(&Number::Fullest), ai_act(&screen, |a| a.flip(Number::Fullest)));
                l.switch(tr("5 hours"), "", ai.numbers.contains(&Number::Session), ai_act(&screen, |a| a.flip(Number::Session)));
                l.switch(tr("Week"), "", ai.numbers.contains(&Number::Week), ai_act(&screen, |a| a.flip(Number::Week)));
                l.switch(tr("Month"), "", ai.numbers.contains(&Number::Month), ai_act(&screen, |a| a.flip(Number::Month)));
            }
            if panel {
                l.section(tr("Where the numbers come from"));
                match st.found.t3 {
                    Some(n) => {
                        let sub =
                            format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", "???????"));
                        l.switch("T3 Code", &sub, ai.t3, ai_act(&screen, |a| a.t3 ^= true))
                    }
                    None => {
                        l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                    }
                }
                if st.claude_ready {
                    l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
                } else {
                    l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
                }
                l.switch("Codex", tr("Reads what it writes down on this PC"), ai.codex, ai_act(&screen, |a| a.codex ^= true));
                match st.found.opencode {
                    Some(n) => {
                        let sub = if !ai.opencode {
                            tr("Reads your OpenCode Go limits from OpenCode on this PC").to_string()
                        } else if n == 0 {
                            tr("No limits in there").to_string()
                        } else {
                            format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", "???????"))
                        };
                        l.switch("OpenCode Go", &sub, ai.opencode, ai_act(&screen, |a| a.opencode ^= true))
                    }
                    None => {
                        l.row("OpenCode Go", tr("Not signed in to OpenCode Go on this PC"), 0.0);
                    }
                }
                for s in &ai.sources {
                    let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                    let sub = match st.found.own.get(s) {
                        Some(0) => tr("No limits in there").to_string(),
                        Some(n) => plural(*n as u64, "account with limits", "accounts with limits", "???????"),
                        None => String::new(),
                    };
                    let gone = s.clone();
                    let sk = screen.clone();
                    l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai_for_mut(&sk).sources.retain(|x| *x != gone))));
                }
                l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
                l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
                if !st.accounts.is_empty() {
                    l.section(tr("Accounts"));
                    for (p, seat) in st.accounts.iter().zip(seats(ai, &st.accounts)) {
                        let used = p.picked(&ai.numbers, utc(st)).into_iter().next().map_or(String::new(), |w| limit(ai, w.used));
                        let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                        let to = |s: Seat| -> Change {
                            let id = p.id.clone();
                            let sk = screen.clone();
                            Rc::new(move |c: &mut Config| {
                                c.ai_for_mut(&sk).accounts.insert(id.clone(), s);
                            })
                        };
                        l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                    }
                }
                l.section(tr("Notifications"));
                l.switch(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), ai.warn, ai_act(&screen, |a| a.warn ^= true));
            }
        }
        Page::Weather => {
            l.section(tr("Weather"));
            let weather = cfg.weather_for(&screen);
            match &weather.town {
                Some(t) => {
                    let sk = screen.clone();
                    l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(move |c| c.weather_for_mut(&sk).town = None)));
                }
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks_sec!(&screen, weather.units, weather_for_mut, units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
        }
        Page::Github => {
            l.section("GitHub");
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Tray => {
            let bar = display.map_or(&cfg.bar, |d| cfg.bar_for(&d.key));
            if island {
                l.section(tr("System tray"));
                l.switch(tr("Show all items"), tr("Adds a button for unpinned tray icons"), bar.tray_all, bar_act(&screen, |b| b.tray_all ^= true));
                l.section(tr("Icons"));
                let icons: Vec<usize> = super::bar::ordered_tray(st, bar, (0..st.tray.len()).filter(|i| super::bar::tray_shown(st, *i)));
                if icons.is_empty() {
                    l.note(tr("No icons in the background"));
                }
                for i in icons {
                    let Some(key) = st.tray_keys.get(i).filter(|k| !k.is_empty()).cloned() else { continue };
                    let t = &st.tray[i];
                    let label = if t.tip.is_empty() { tr("App in the background").to_string() } else { t.tip.replace(['\r', '\n'], " ") };
                    let on = bar.order.contains(&Island::Tray) && (bar.tray_pins.is_empty() || bar.tray_pins.contains(&key));
                    l.switch(&label, tr("Show on the bar"), on, Act::TrayPin(key, !on));
                }
            }
            if panel {
                l.section(tr("System tray"));
                l.switch(tr("Show icons in quick settings"), tr("Shows background tray icons in the quick settings panel"), bar.quick_tray, bar_act(&screen, |b| b.quick_tray ^= true));
            }
        }
        Page::DynamicLock => {
            let lock = &cfg.lock;
            l.section(tr("Dynamic lock"));
            l.switch(tr("Dynamic lock"), tr("Lock the computer when the phone leaves"), lock.enabled, Act::LockToggle);
            l.note(tr("One click on the island opens its panel; double-click toggles the lock. The phone is watched with Bluetooth while the island is on the bar or the lock is enabled."));
            l.section(tr("Phone"));
            if st.phone_devices.is_empty() {
                l.note(if st.phone_scanned { tr("No paired Bluetooth devices found") } else { tr("Looking for paired Bluetooth devices…") });
            } else {
                for d in &st.phone_devices {
                    let on = lock.device == d.id;
                    let sub = if d.connected { tr("Connected") } else { tr("Paired") };
                    l.switch(&d.name, sub, on, Act::LockDevice(d.id.clone(), d.name.clone()));
                }
            }
            l.button(tr("Paired Bluetooth devices"), tr("The phone is the Bluetooth key; no phone app is needed"), tr("Scan again"), Act::LockDevices);
            if lock.device.is_empty() {
                l.note(tr("Choose the phone to watch above."));
            }
            l.section(tr("Timing"));
            l.pick(
                tr("Lock after losing signal"),
                tr("Seconds without the phone before the computer locks"),
                picks!(cfg.lock.absent_secs, lock.absent_secs; "15 s" => 15u32, "30 s" => 30, "45 s" => 45, "60 s" => 60, "90 s" => 90, "120 s" => 120),
            );
            l.pick(
                tr("Only when idle"),
                tr("Wait until the keyboard and mouse have been quiet this long; Off locks even while in use"),
                picks!(cfg.lock.idle_secs, lock.idle_secs; tr("Off") => 0u32, "15 s" => 15, "30 s" => 30, "60 s" => 60),
            );
            l.note(tr("A phone that has not been seen since startup, enabling or unlocking will not lock the computer. Bluetooth being off on this computer also never locks it."));
        }
        Page::Battery => {
            let battery = cfg.battery_for(&screen);
            if island {
                l.section(tr("On the bar"));
                l.pick(
                    tr("Show"),
                    "",
                    &[
                        (tr("Lowest device"), !battery.all_on_bar, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.battery_for_mut(&k).all_on_bar = false) as Change
                        }),
                        (tr("All devices"), battery.all_on_bar, {
                            let k = screen.clone();
                            Rc::new(move |c: &mut Config| c.battery_for_mut(&k).all_on_bar = true)
                        }),
                    ],
                );
                l.switch(tr("Compact two lines"), tr("Smaller text in two rows when several devices are shown"), battery.compact, battery_act(&screen, |b| b.compact ^= true));
                l.switch(tr("Show device names"), tr("Off hides only the device name"), !battery.hide_names, battery_act(&screen, |b| b.hide_names ^= true));
                l.switch(tr("Show device profile"), tr("Shows the active configuration name after the percentage"), battery.show_profile, battery_act(&screen, |b| b.show_profile ^= true));
            }
            if panel {
                l.section("Battery Hub");
                match &st.hub {
                    Some(s) => {
                        let n = s.ordered(&battery.hidden).len() as u64;
                        let sub = plural(n, "device", "devices", "???");
                        l.row(tr("Battery Hub is running"), &sub, 0.0);
                    }
                    None => {
                        l.row(tr("Battery Hub is not running"), tr("Open Battery Hub to see device levels"), 0.0);
                    }
                }
                if let Some(exe) = super::widgets::hub_exe(st, monitor) {
                    l.button(tr("Open Battery Hub"), "", tr("Open"), Act::Url(exe));
                }
                l.field(tr("Battery Hub executable"), tr("Leave empty to use the path Battery Hub saved"), Field::BatteryExe, tr("Path to BatteryHub.App.exe"));
                l.section(tr("Devices"));
                match &st.hub {
                    Some(s) if s.devices.is_empty() => l.note(tr("No devices in Battery Hub")),
                    Some(s) => {
                        for d in s.ordered(&[]) {
                            let on = !battery.hidden.contains(&d.id);
                            let sub = match (d.online, d.level) {
                                (true, Some(l)) => format!("{l}%"),
                                (true, None) => tr("Unknown").to_string(),
                                (false, _) => tr("Offline").to_string(),
                            };
                            let id = d.id.clone();
                            let sk = screen.clone();
                            let name = super::widgets::hub_name(st, monitor, d);
                            l.switch(
                                if name.is_empty() { d.name.as_str() } else { name },
                                &sub,
                                on,
                                Act::Set(Rc::new(move |c| {
                                    let battery = c.battery_for_mut(&sk);
                                    if battery.hidden.contains(&id) {
                                        battery.hidden.retain(|x| *x != id);
                                    } else {
                                        battery.hidden.push(id.clone());
                                    }
                                })),
                            );
                            let field = Field::DeviceName(d.id.clone());
                            l.field(tr("Display name"), tr("Empty uses the device name; a space hides it"), field, &d.name);
                            let choice = battery.icons.get(&d.id).map(|s| s.as_str()).unwrap_or("");
                            let ctl = 5.0 * 34.0 + 4.0 * 4.0;
                            if let Some(q) = l.row(tr("Icon"), "", ctl) {
                                let ui = &mut *l.ui;
                                let mut x = q.right() - ctl;
                                for (value, glyph, label) in [
                                    ("", g::RESTART, "Automatic"),
                                    ("mouse", g::MOUSE, "Mouse"),
                                    ("keyboard", g::KEYBOARD, "Keyboard"),
                                    ("headset", g::HEADPHONES, "Headset"),
                                    ("gamepad", g::GAMEPAD, "Gamepad"),
                                ] {
                                    let r = rect(x, q.cy() - 15.0, 34.0, 30.0);
                                    let on = choice == value;
                                    ui.p.fill(r, 9.0, if on { ui.c.accent.alpha(0.26) } else { ui.c.track });
                                    ui.p.icon(glyph, r, 15.0, if on { ui.c.accent } else { ui.c.dim });
                                    let id = d.id.clone();
                                    let sk = screen.clone();
                                    let v = value.to_string();
                                    let act = Act::Set(Rc::new(move |c: &mut Config| {
                                        let battery = c.battery_for_mut(&sk);
                                        if v.is_empty() {
                                            battery.icons.remove(&id);
                                        } else {
                                            battery.icons.insert(id.clone(), v.clone());
                                        }
                                    }));
                                    let s = ui.spot(r, tr(label), 9.0, act);
                                    s.role = Role::Radio(on);
                                    s.tip = Some(tr(label).into());
                                    x += 38.0;
                                }
                            }
                            let key = format!("{DEVICE_ICON}{}", d.id);
                            match battery.icons.get(&d.id).filter(|s| s.contains(":\\")) {
                                Some(path) => {
                                    l.buttons(
                                        tr("Picture"),
                                        &smooth_platform::util::file_stem(path),
                                        &[(tr("Change icon…"), Act::ChooseIcon(key.clone())), (tr("Original icon"), Act::ResetIcon(key))],
                                    );
                                }
                                None => l.button(tr("Picture"), tr("A picture instead of the built-in icon"), tr("Change icon…"), Act::ChooseIcon(key)),
                            }
                        }
                    }
                    None => l.note(tr("Start Battery Hub to see its devices here.")),
                }
            }
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub, OpenCode Go limits. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_list_follows_the_bar_order_then_the_ones_off_it() {
        let order = [Island::Tray, Island::Apps, Island::Pill];
        let shown = island_order(&order);
        assert_eq!(&shown[..3], &order);
        assert_eq!(shown.len(), Island::ALL.len());
        assert_eq!(shown[3..].iter().filter(|i| order.contains(i)).count(), 0);
    }

    #[test]
    fn island_drag_keys_round_trip() {
        for i in Island::ALL.iter().copied() {
            assert_eq!(parse_island_drag_key(&island_drag_key(i)), Some(i));
        }
        assert_eq!(parse_island_drag_key("other"), None);
    }
}
