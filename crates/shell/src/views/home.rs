//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::config::Home;
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const W: f32 = 760.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
const GAP: f32 = 16.0;
const COL_HEAD: f32 = 28.0;
const EMPTY_TODO: f32 = 96.0;
const EMPTY_NOTES: f32 = 118.0;
const NOTE_ROW: f32 = 62.0;
const OLD_ROW: f32 = 54.0;

/// The view on show. Overview always shows to do and notifications side by side; Stash is its own tab.
fn view(st: &State, home: &Home) -> Option<Tab> {
    if !home.todo && !home.notifications {
        return home.stash.then_some(Tab::Stash);
    }
    if home.stash && st.tab == Tab::Stash {
        Some(Tab::Stash)
    } else {
        Some(Tab::Overview)
    }
}
fn segments(home: &Home) -> bool {
    home.stash && (home.todo || home.notifications)
}
fn split(a: Rect, todo: bool, notes: bool) -> (Option<Rect>, Option<Rect>) {
    match (todo, notes) {
        (true, true) => {
            let c = a.columns(2, GAP);
            (Some(c[0]), Some(c[1]))
        }
        (true, false) => (Some(a), None),
        (false, true) => (None, Some(a)),
        _ => (None, None),
    }
}
fn todo_height(st: &State) -> f32 {
    if st.todos.is_empty() {
        EMPTY_TODO
    } else {
        st.todos.len() as f32 * 36.0
    }
}
fn old_notes<'a>(st: &'a State, n: &Note) -> &'a [Note] {
    n.key().and_then(|k| st.note_history.get(&k)).map_or(&[], Vec::as_slice)
}
fn old_open(st: &State, n: &Note) -> bool {
    n.key().is_some_and(|k| st.note_open.contains(&k))
}
fn notes_height(st: &State) -> f32 {
    if st.notes.is_empty() {
        if st.notes_denied {
            EMPTY_NOTES
        } else {
            EMPTY_TODO
        }
    } else {
        let rows: f32 = st.notes.iter().map(|n| NOTE_ROW + if old_open(st, n) { old_notes(st, n).len() as f32 * OLD_ROW } else { 0.0 }).sum();
        rows + 8.0
    }
}
fn content_height(st: &State, home: &Home) -> f32 {
    let mut h = EMPTY_TODO;
    if home.todo {
        h = h.max(todo_height(st));
    }
    if home.notifications {
        h = h.max(notes_height(st));
    }
    h
}
fn overview_height(st: &State, home: &Home) -> f32 {
    content_height(st, home).max(home.min_height)
}
fn visible_height(st: &State, home: &Home) -> f32 {
    overview_height(st, home)
}
pub fn size(st: &State, home: &Home, ctx: Ctx) -> (f32, f32) {
    let h = home;
    let mut y = PAD + 42.0 + 12.0;
    if h.media && st.track.is_some() {
        y += 116.0 + 10.0;
    }
    if let Some(t) = view(st, home) {
        if segments(home) {
            y += 36.0 + 10.0;
        }
        match t {
            Tab::Stash => y += LIST + 10.0,
            _ => {
                y += COL_HEAD + 8.0;
                if home.todo {
                    y += 36.0 + 6.0;
                }
                y += visible_height(st, home) + 10.0;
            }
        }
    }
    (W.min(ctx.w - 24.0), y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = ui.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(42.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Home)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    ui.text(&greeting(st), rect(head.x, head.y + 6.0, head.w, 26.0), 19.0, 600, c.text);

    if h.media && st.track.is_some() {
        media(ui, a.cut_top(116.0));
        a.cut_top(10.0);
    }
    let Some(on) = view(st, ui.home) else { return };
    if segments(ui.home) {
        let items = vec![(tr("Overview").to_string(), on == Tab::Overview, Act::Tab(Tab::Overview)), (tr("Stash").to_string(), on == Tab::Stash, Act::Tab(Tab::Stash))];
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
    }
    match on {
        Tab::Stash => {
            let list = a.cut_top(LIST);
            a.cut_top(10.0);
            let rows = st.stash.items.len();
            if rows == 0 {
                ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you"));
            } else {
                ui.out.body = Some((list, rows as f32 * 46.0 + 34.0));
            }
        }
        _ => {
            let head = a.cut_top(COL_HEAD);
            a.cut_top(8.0);
            let (lt, rt) = split(head, ui.home.todo, ui.home.notifications);
            if let Some(r) = lt {
                let n = st.todos.iter().filter(|t| !t.done).count();
                let title = if n > 0 { format!("{}  {n}", tr("To do")) } else { tr("To do").to_string() };
                ui.text(&title, r.inset(4.0, 0.0), 13.0, 600, c.dim);
            }
            if let Some(r) = rt {
                let n = st.unread();
                let title = if n > 0 { format!("{}  {n}", tr("Notifications")) } else { tr("Notifications").to_string() };
                let mut r = r;
                if !st.notes.is_empty() {
                    let w = (ui.p.measure(tr("Clear everything"), 11.5, 600) + 25.0).min(r.w * 0.55);
                    let b = rect(r.right() - w, r.y + 1.0, w, 26.0);
                    ui.button(b, None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
                    r.cut_right(w + 4.0);
                }
                ui.text(&title, r.inset(4.0, 0.0), 13.0, 600, c.dim);
            }
            let foot = if ui.home.todo {
                let f = a.cut_bottom(36.0);
                a.cut_bottom(6.0);
                Some(f)
            } else {
                None
            };
            let content = content_height(st, ui.home);
            let body = a.cut_top(visible_height(st, ui.home));
            let (ft, _) = split(foot.unwrap_or_default(), ui.home.todo, ui.home.notifications);
            if let Some(r) = ft {
                ui.field(r, Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            }
            ui.out.body = Some((body, content.max(body.h)));
        }
    }
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} min", s / 60),
        3600..=86399 => format!("{} h", s / 3600),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days", "天"),
    }
}

fn stash_body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    for i in &st.stash.items {
        let mut r = a.cut_top(46.0);
        let hit = rect(r.x, r.y + 1.0, r.w, 44.0);
        let title = super::clips::title(i);
        let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
        let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
        s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
        s.take = Some(i.id);
        r.cut_left(6.0);
        super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
        r.cut_left(10.0);
        ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
        if i.pinned {
            ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
        }
        ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if sub.is_empty() {
            ui.text(&title, r, 13.0, 400, c.text);
        } else {
            ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
            ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
        }
    }
    let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
    ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
    ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
}

fn todo_body(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.todos.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, EMPTY_TODO), g::TODO, tr("All done"), tr("Write down what you must not forget"));
        return;
    }
    for (i, t) in st.todos.iter().enumerate() {
        let mut r = a.cut_top(36.0);
        let hit = rect(r.x, r.y + 1.0, r.w, 34.0);
        let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
        s.role = Role::Toggle(t.done);
        r.cut_left(8.0);
        let b = r.cut_left(20.0).center(18.0, 18.0);
        if t.done {
            ui.p.fill(b, 6.0, c.accent);
            ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
        } else {
            ui.p.stroke(b, 6.0, 1.6, c.faint);
        }
        r.cut_left(10.0);
        ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
        ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
    }
}

fn notes_body(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.notes.is_empty() {
        if st.notes_denied {
            let list = rect(a.x, a.y, a.w, EMPTY_NOTES);
            ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
            let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
            ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
        } else {
            ui.empty(rect(a.x, a.y, a.w, EMPTY_TODO), g::BELL, tr("No notifications"), tr("Enjoy the quiet"));
        }
        return;
    }
    for n in &st.notes {
        let old = old_notes(st, n);
        let open = !old.is_empty() && old_open(st, n);
        let mut r = a.cut_top(NOTE_ROW);
        let hit = rect(r.x, r.y + 1.0, r.w, NOTE_ROW - 2.0);
        ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
        r.cut_left(8.0);
        ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
        r.cut_left(10.0);
        ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        if !old.is_empty() {
            let b = r.cut_right(36.0).center(30.0, 26.0);
            ui.p.fill(b, 13.0, c.track);
            ui.p.icon(if open { g::DOWN } else { g::RIGHT }, rect(b.x + 4.0, b.y, 14.0, b.h), 10.0, c.dim);
            ui.center(&old.len().to_string(), rect(b.x + 17.0, b.y, 16.0, b.h), 11.0, 600, c.dim);
            let label = format!("{} ({})", tr("Older versions"), old.len());
            ui.spot(b, &label, 13.0, Act::NoteHistory(n.id)).role = Role::Toggle(open);
        }
        ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
        ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
        let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
        ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
        if open {
            let top = a.y;
            for (i, o) in old.iter().enumerate() {
                let mut hr = a.cut_top(OLD_ROW);
                let hit = rect(hr.x + 56.0, hr.y + 1.0, hr.w - 62.0, OLD_ROW - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", o.app, o.title, o.body), 10.0, Act::NoteOpenOld(n.id, i));
                hr.cut_left(60.0);
                hr.cut_right(6.0);
                ui.right(&ago(st, o.at), rect(hr.right() - 60.0, hr.y + 5.0, 56.0, 16.0), 11.0, 400, c.faint);
                ui.text(&o.title, rect(hr.x, hr.y + 5.0, hr.w - 64.0, 18.0), 12.0, 600, c.dim);
                let body = if o.body.is_empty() { o.app.clone() } else { o.body.replace('\n', " ") };
                ui.p.text(&body, rect(hr.x, hr.y + 22.0, hr.w, 30.0), smooth_compose::TextStyle { size: 11.5, weight: 400, align: Align::Left, color: c.faint, wrap: true });
            }
            ui.p.fill(rect(a.x + 49.0, top + 6.0, 1.5, (old.len() as f32 * OLD_ROW - 12.0).max(0.0)), 1.0, c.track);
        }
    }
}

pub fn body(ui: &mut Ui) {
    let Some(t) = view(ui.st, ui.home) else { return };
    let a = ui.p.area();
    match t {
        Tab::Stash => stash_body(ui, a),
        _ => {
            let (lt, rt) = split(a, ui.home.todo, ui.home.notifications);
            if let Some(mut c) = lt {
                todo_body(ui, &mut c);
            }
            if let Some(mut c) = rt {
                notes_body(ui, &mut c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_minimum_height_follows_the_screen_instead_of_stopping_at_320() {
        let st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, chinese: false, accent: None });
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        let (_, short) = size(&st, &Home { min_height: 320.0, ..Default::default() }, ctx);
        let (_, taller) = size(&st, &Home { min_height: 500.0, ..Default::default() }, ctx);
        assert!(taller > short);
        let (_, capped) = size(&st, &Home { min_height: 9999.0, ..Default::default() }, ctx);
        assert_eq!(capped, ctx.h - 24.0);
    }
}
