//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

/// Pin an app to a bar and stop hiding it.
fn pin_app(bar: &mut smooth_core::config::Bar, id: String) {
    let pins = bar.pins.get_or_insert_with(Vec::new);
    if !pins.contains(&id) {
        pins.push(id.clone());
    }
    bar.hidden_apps.retain(|h| h != &id);
}

/// Hide an app from a bar, also taking away an explicit pin.
fn hide_app(bar: &mut smooth_core::config::Bar, id: String) {
    if let Some(pins) = &mut bar.pins {
        pins.retain(|p| p != &id);
    }
    if !bar.hidden_apps.contains(&id) {
        bar.hidden_apps.push(id);
    }
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        let keep_menu = matches!(&a, Act::Field(Field::StartGroup(_)) | Act::StartGroupEdit(_));
        if at.slot == Slot::Menu && !keep_menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(self.st.bar_at(at.monitor), p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let bar = self.st.bar_at(at.monitor);
                    let from = ((bar.floating_panels && panel_owner(&w).is_some()) || matches!(w, What::Widget(Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let screen = self.screen_key(at.monitor);
                self.set(move |c| {
                    let bar = match &screen {
                        Some(k) => c.bar_for_mut(k),
                        None => &mut c.bar,
                    };
                    pin_app(bar, id);
                });
            }
            Act::Unpin(id) => {
                let screen = self.screen_key(at.monitor);
                let bar = screen.as_deref().map_or(&self.st.cfg.bar, |k| self.st.cfg.bar_for(k));
                let mut v = bar.pins.clone().unwrap_or_default();
                v.retain(|p| *p != id);
                self.set(move |c| match &screen {
                    Some(k) => c.bar_for_mut(k).pins = Some(v),
                    None => c.bar.pins = Some(v),
                });
            }
            Act::StartPin(id, on) => {
                use crate::views::start::{layout, save_layout, StartSlot};
                let screen = self.screen_key(at.monitor);
                let bar = screen.as_deref().map_or(&self.st.cfg.bar, |k| self.st.cfg.bar_for(k));
                let mut start = self.st.cfg.start.clone();
                let mut slots = layout(&self.st, bar);
                slots.retain(|s| !matches!(s, StartSlot::Item(x) if *x == id));
                for g in &mut start.groups {
                    g.items.retain(|p| *p != id);
                }
                if on {
                    slots.push(StartSlot::Item(id));
                }
                save_layout(&mut start, &slots);
                self.set(move |c| c.start = start);
            }
            Act::StartGroupNew => {
                use crate::views::start::{layout, save_layout, StartSlot};
                let screen = self.screen_key(self.panel_monitor());
                let bar = screen.as_deref().map_or(&self.st.cfg.bar, |k| self.st.cfg.bar_for(k));
                let mut start = self.st.cfg.start.clone();
                let existing = crate::views::start::groups(&self.st, bar);
                let n = (1usize..).find(|n| existing.iter().all(|g| g.name != tr("Group {}").replace("{}", &n.to_string()))).unwrap_or(1);
                let mut slots = layout(&self.st, bar);
                let named = start.groups.len();
                start.groups.push(smooth_core::config::StartGroup { name: tr("Group {}").replace("{}", &n.to_string()), items: vec![] });
                slots.push(StartSlot::Group(named));
                save_layout(&mut start, &slots);
                self.set(move |c| c.start = start);
            }
            Act::StartGroupEdit(idx) => {
                if let Some(name) = self.st.cfg.start.groups.get(idx).map(|g| g.name.clone()) {
                    let f = Field::StartGroup(idx);
                    self.st.drafts.insert(f.clone(), TextBox::new(&name));
                    self.set_field(Some(f));
                }
            }
            Act::StartGroupDelete(idx) => {
                use crate::views::start::{layout, save_layout, StartSlot};
                self.set_field(None);
                let screen = self.screen_key(self.panel_monitor());
                let bar = screen.as_deref().map_or(&self.st.cfg.bar, |k| self.st.cfg.bar_for(k));
                let mut start = self.st.cfg.start.clone();
                let Some(removed) = start.groups.get(idx).cloned() else { return };
                let old = layout(&self.st, bar);
                let mut slots = vec![];
                for s in old {
                    match s {
                        StartSlot::Group(n) if n == idx => slots.extend(removed.items.iter().cloned().map(StartSlot::Item)),
                        StartSlot::Group(n) if n > idx => slots.push(StartSlot::Group(n - 1)),
                        other => slots.push(other),
                    }
                }
                start.groups.remove(idx);
                save_layout(&mut start, &slots);
                self.st.drafts.retain(|f, _| !matches!(f, Field::StartGroup(_)));
                self.set(move |c| c.start = start);
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => {
                let screen = self.screen_key(at.monitor);
                self.set(move |c| {
                    let bar = match &screen {
                        Some(k) => c.bar_for_mut(k),
                        None => &mut c.bar,
                    };
                    hide_app(bar, id);
                });
            }
            Act::ChooseIcon(id) => {
                self.icon_target = self.screen_key(at.monitor);
                if !matches!(self.panel(), Some(What::Settings(Page::Battery))) {
                    self.close(false);
                }
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => {
                let screen = self.screen_key(at.monitor);
                self.set(move |c| {
                    if let Some(dev) = id.strip_prefix(DEVICE_ICON) {
                        match &screen {
                            Some(k) => {
                                c.battery_for_mut(k).icons.remove(dev);
                            }
                            None => {
                                c.battery.icons.remove(dev);
                            }
                        }
                    } else {
                        match &screen {
                            Some(k) => {
                                c.bar_for_mut(k).icons.remove(&id);
                            }
                            None => {
                                c.bar.icons.remove(&id);
                            }
                        }
                    }
                });
            }
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                if self.panel() == Some(&What::Switcher) {
                    self.end_switch();
                } else {
                    self.close(false);
                }
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.remove_switch(h);
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus(secs) => self.timer(secs, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::SettingsTab(t) => {
                self.set_field(None);
                self.st.settings_tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                self.open_note(note, at);
            }
            Act::NoteOpenOld(id, i) => {
                let note = self.st.notes.iter().find(|n| n.id == id).and_then(|n| n.key()).and_then(|k| self.st.note_history.get(&k)?.get(i).cloned());
                self.open_note(note, at);
            }
            Act::NoteHistory(id) => {
                if let Some(k) = self.st.notes.iter().find(|n| n.id == id).and_then(|n| n.key()) {
                    if !self.st.note_open.remove(&k) {
                        self.st.note_open.insert(k);
                    }
                }
                self.dirty |= topic::NOTES;
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.note_history.clear();
                self.st.note_open.clear();
                self.notes_all.clear();
                self.note_history.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::AddNotifyFilter => self.add_notify_filter(),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Input(id) => {
                self.st.sound.input.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::InputDevice(id));
                self.dirty |= topic::SOUND;
            }
            Act::Spatial(id) => {
                self.st.sound.spatial.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Spatial(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),
            Act::TrayPin(key, on) => {
                let keys: Vec<String> = self
                    .st
                    .tray
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| !t.hidden && !t.of_windows() && t.image.is_some())
                    .filter_map(|(i, _)| self.st.tray_keys.get(i).filter(|k| !k.is_empty()).cloned())
                    .collect();
                let screen = self.screen_key(at.monitor);
                self.set(move |c| {
                    let bar = match &screen {
                        Some(k) => c.bar_for_mut(k),
                        None => &mut c.bar,
                    };
                    if on {
                        if !bar.tray_pins.contains(&key) {
                            bar.tray_pins.push(key.clone());
                        }
                        if !bar.order.contains(&Island::Tray) {
                            let at = bar.order.iter().position(|i| *i == Island::Apps).unwrap_or(bar.order.len());
                            bar.order.insert(at, Island::Tray);
                        }
                    } else {
                        if bar.tray_pins.is_empty() {
                            bar.tray_pins = keys.iter().filter(|k| **k != key).cloned().collect();
                        } else {
                            bar.tray_pins.retain(|k| k != &key);
                        }
                        if bar.tray_pins.is_empty() {
                            bar.order.retain(|i| *i != Island::Tray);
                        }
                    }
                })
            }

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Command(target, args, admin) => {
                self.expect();
                self.close(false);
                util::thread("open", move || {
                    util::run(&target, &args, admin);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                let screen = self.screen_key(at.monitor);
                self.set(move |c| match &screen {
                    Some(k) => c.weather_for_mut(k).town = Some(t),
                    None => c.weather.town = Some(t),
                });
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::ApplyProfile(name) => {
                let Some(screen) = self.screen_key(at.monitor) else { return };
                let changed = self.st.cfg.profiles.items.contains_key(&name) && self.st.cfg.profiles.screens.get(&screen) != Some(&name);
                if changed {
                    self.set(|c| {
                        c.assign_profile(&screen, Some(&name));
                    });
                    self.profiles_changed();
                }
            }
            Act::OverwriteProfile(name) => {
                let had = self.st.cfg.profiles.items.contains_key(&name);
                let screen = self.screen_key(at.monitor).unwrap_or_default();
                self.set(|c| {
                    c.overwrite_profile_of(&screen, &name);
                });
                if had {
                    self.profiles_changed();
                }
            }
            Act::DeleteProfile(name) => {
                let had = self.st.cfg.profiles.items.contains_key(&name);
                self.set(|c| {
                    c.remove_profile(&name);
                });
                if had {
                    self.profiles_changed();
                }
            }
            Act::AssignProfile(key, profile) => {
                let changed = match &profile {
                    Some(n) => self.st.cfg.profiles.items.contains_key(n) && self.st.cfg.profiles.screens.get(&key) != Some(n),
                    None => self.st.cfg.profiles.screens.contains_key(&key),
                };
                if changed {
                    self.set(|c| {
                        c.assign_profile(&key, profile.as_deref());
                    });
                    self.profiles_changed();
                }
            }
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::BatteryRefresh => {
                jobs::battery_hub(&self.link, true);
            }
            Act::LockClick => {
                let now = Instant::now();
                let again = self.lock_click.take().is_some_and(|(m, t)| m == at.monitor && t.elapsed() < tray::double_click_time());
                if again {
                    self.cancel(Tick::LockClick);
                    self.toggle_dynamic_lock();
                } else {
                    self.lock_click = Some((at.monitor, now));
                    self.later(Tick::LockClick, tray::double_click_time().as_millis() as u64);
                }
            }
            Act::LockToggle => self.toggle_dynamic_lock(),
            Act::LockPause(mins) => {
                let now = Instant::now();
                match mins {
                    Some(m) => {
                        if let Some(until) = now.checked_add(Duration::from_secs(m as u64 * 60)) {
                            self.st.lock.pause(until, now);
                        }
                    }
                    None => self.st.lock.resume(now),
                }
                self.after_lock();
            }
            Act::LockDevice(id, name) => self.choose_lock_device(id, name),
            Act::LockDevices => {
                self.st.phone_scanned = false;
                jobs::phone_devices(&self.link);
                self.dirty |= topic::LOCK;
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// Open what a notification points at.
    fn open_note(&mut self, note: Option<notify::Note>, at: At) {
        // The Snipping Tool's own notice opens its editor with the picture it just took.
        if note.as_ref().is_some_and(|n| n.aumid.starts_with(crate::clips::SNIPPING)) {
            let latest = self.st.shot.and_then(|s| self.st.stash.get(s.id)).or_else(|| self.st.stash.items.iter().find(|i| i.picture.is_some_and(|p| p.shot)));
            if let Some(path) = latest.and_then(|i| i.face()).map(str::to_string) {
                self.draw_on(path);
                return;
            }
        }
        match note {
            Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
            Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
            _ => {}
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let key = self.notes_all.iter().chain(self.st.notes.iter()).find(|n| n.id == id).and_then(|n| n.key());
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
            self.notes_all.retain(|n| n.id != id);
            if let Some(k) = key {
                self.note_history.remove(&k);
                self.st.note_history.remove(&k);
                self.st.note_open.remove(&k);
            }
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f.clone()).trim().to_string();
        let key = f.clone();
        let clear = move |a: &mut App| {
            a.st.drafts.insert(key.clone(), TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f.clone() {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Profile => {
                if !text.is_empty() {
                    clear(self);
                    self.set_field(None);
                    let name = text.clone();
                    let screen = self.screen_key(self.panel_monitor());
                    self.set(|c| match &screen {
                        Some(k) => {
                            c.save_profile_of(k, &name);
                        }
                        None => {
                            c.save_profile(&name);
                        }
                    });
                    self.profiles_changed();
                }
            }
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f.clone(), e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    let screen = self.screen_key(self.panel_monitor());
                    self.set(move |c| match &screen {
                        Some(k) => c.weather_for_mut(k).town = Some(t),
                        None => c.weather.town = Some(t),
                    });
                }
            }
            Field::Calendar => {
                let raw = text.trim().trim_matches('"');
                if raw.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if let Some(url) = smooth_core::ics::feed_url(raw) {
                    clear(self);
                    self.set_field(None);
                    let screen = self.screen_key(self.panel_monitor());
                    self.set(move |c| {
                        let feeds = match &screen {
                            Some(k) => c.feeds_for_mut(k),
                            None => &mut c.feeds,
                        };
                        if !feeds.calendars.contains(&url) {
                            feeds.calendars.push(url)
                        }
                    });
                } else {
                    self.say(tr("Paste an https:// .ics address, a Google Calendar link or its ID"), "");
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    let screen = self.screen_key(self.panel_monitor());
                    self.set(move |c| {
                        let ai = match &screen {
                            Some(k) => c.ai_for_mut(k),
                            None => &mut c.ai,
                        };
                        if !ai.sources.contains(&from) {
                            ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::NotifyFilterApp | Field::NotifyFilterTitle | Field::NotifyFilterBody => self.add_notify_filter(),
            Field::Name | Field::Font | Field::Github | Field::BatteryExe | Field::HomeMinHeight | Field::DeviceName(_) => self.set_field(None),
            Field::StartGroup(_) => {
                self.set_field(None);
                self.st.drafts.remove(&f);
            }
        }
    }
    /// Add a notification filter from the three fields under Settings → Home → Notifications.
    fn add_notify_filter(&mut self) {
        let text = |f: Field| self.st.draft(f).trim().to_string();
        let rule = smooth_core::config::NotifyFilter { app: text(Field::NotifyFilterApp), title: text(Field::NotifyFilterTitle), body: text(Field::NotifyFilterBody) };
        if rule.app.is_empty() && rule.title.is_empty() && rule.body.is_empty() {
            return;
        }
        if let Err(e) = smooth_core::notify_filter::check(&rule) {
            self.say(tr("Invalid regular expression"), &e);
            return;
        }
        let screen = self.screen_key(self.panel_monitor());
        self.set(move |c| {
            let alerts = match &screen {
                Some(k) => c.alerts_for_mut(k),
                None => &mut c.alerts,
            };
            if !alerts.filters.contains(&rule) {
                alerts.filters.push(rule);
            }
        });
        for f in [Field::NotifyFilterApp, Field::NotifyFilterTitle, Field::NotifyFilterBody] {
            self.st.drafts.insert(f, TextBox::default());
        }
        self.set_field(None);
        self.dirty |= topic::EDIT;
    }
    /// Rebuild the screens after a profile or screen assignment changed.
    fn profiles_changed(&mut self) {
        let open = self.shown.panel.clone();
        self.start_over();
        if let Some(p) = open {
            self.open(p.what, Some(p.monitor), None);
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field.clone() else { return };
        let raw = self.st.draft(f.clone()).to_string();
        let t = raw.trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                let screen = self.screen_key(self.panel_monitor());
                self.set(move |c| match &screen {
                    Some(k) => c.feeds_for_mut(k).github = name,
                    None => c.feeds.github = name,
                })
            }
            Field::BatteryExe => {
                let screen = self.screen_key(self.panel_monitor());
                self.set(move |c| match &screen {
                    Some(k) => c.battery_for_mut(k).exe = t,
                    None => c.battery.exe = t,
                })
            }
            Field::HomeMinHeight => {
                let screen = self.screen_key(self.panel_monitor());
                let current = match &screen {
                    Some(k) => self.st.cfg.home_for(k).min_height,
                    None => self.st.cfg.home.min_height,
                };
                let lower = t.to_ascii_lowercase();
                let clean = lower.strip_suffix("px").unwrap_or(&lower).trim();
                let value = clean.parse::<f32>().ok().filter(|v| v.is_finite()).map_or(current, |v| v.round().max(80.0));
                self.set(|c| match &screen {
                    Some(k) => c.home_for_mut(k).min_height = value,
                    None => c.home.min_height = value,
                });
                self.st.drafts.insert(Field::HomeMinHeight, TextBox::new(&format!("{value:.0} px")));
                self.dirty |= topic::EDIT;
            }
            Field::DeviceName(id) => {
                let value = if raw.is_empty() {
                    None
                } else if t.is_empty() {
                    Some(" ".to_string())
                } else {
                    Some(t)
                };
                let screen = self.screen_key(self.panel_monitor());
                self.set(move |c| {
                    let bat = match &screen {
                        Some(k) => c.battery_for_mut(k),
                        None => &mut c.battery,
                    };
                    match value {
                        None => {
                            bat.names.remove(&id);
                        }
                        Some(name) => {
                            bat.names.insert(id, name);
                        }
                    }
                });
            }
            Field::StartGroup(idx) if !t.is_empty() => {
                self.set(move |c| {
                    if let Some(g) = c.start.groups.get_mut(idx) {
                        g.name = t;
                    }
                });
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Bar;
    #[test]
    fn pinning_shows_a_hidden_app_and_hiding_unpins_it() {
        let mut bar = Bar { pins: Some(vec!["keep".into()]), ..Bar::default() };
        hide_app(&mut bar, "app".into());
        hide_app(&mut bar, "app".into());
        assert_eq!(bar.hidden_apps, ["app"]);
        pin_app(&mut bar, "app".into());
        assert_eq!(bar.pins, Some(vec!["keep".to_string(), "app".to_string()]));
        assert!(bar.hidden_apps.is_empty());
        pin_app(&mut bar, "app".into());
        assert_eq!(bar.pins.as_ref().unwrap().len(), 2, "no duplicate pin");
        hide_app(&mut bar, "app".into());
        assert_eq!(bar.pins, Some(vec!["keep".to_string()]));
        assert_eq!(bar.hidden_apps, ["app"]);
    }
}
