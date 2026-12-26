//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Bar, StartGroup};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;
const GROUP_HEAD: f32 = 36.0;
const GROUP_GAP: f32 = 6.0;
const EMPTY_GROUP: f32 = 56.0;
/// Prefix of a group's drop zone in `Spot::drag`.
pub const GROUP_DRAG: &str = "start-group:";

/// Pinned items by group: the default Pinned group first, then its named groups.
pub fn groups(st: &State, bar: &Bar) -> Vec<StartGroup> {
    let default = match &bar.start_pins {
        Some(p) => p.clone(),
        None => bar.pins.as_deref().unwrap_or(&st.taskbar_pins).to_vec(),
    };
    let mut out = Vec::with_capacity(1 + bar.start_groups.len());
    out.push(StartGroup { name: String::new(), items: default });
    out.extend(bar.start_groups.iter().cloned());
    out
}

/// Store groups back into the bar configuration.
pub fn set_groups(bar: &mut Bar, groups: &[StartGroup]) {
    let Some((first, rest)) = groups.split_first() else { return };
    bar.start_pins = Some(first.items.clone());
    bar.start_groups = rest.to_vec();
}

/// What is pinned in Start: the user's choice, or else the taskbar's pins, across all groups.
pub fn pinned(st: &State, bar: &Bar) -> Vec<String> {
    groups(st, bar).into_iter().flat_map(|g| g.items).collect()
}

fn rows(n: usize) -> f32 {
    n.div_ceil(COLS) as f32
}
fn body_height(items: &[String], empty: f32) -> f32 {
    if items.is_empty() {
        empty
    } else {
        rows(items.len()) * TILE
    }
}
/// The full height of the Pinned section, group headers and gaps included.
fn pinned_height(st: &State, bar: &Bar) -> f32 {
    let all = groups(st, bar);
    let Some((first, rest)) = all.split_first() else { return 0.0 };
    let mut h = 30.0 + body_height(&first.items, TILE);
    for g in rest {
        h += GROUP_HEAD + body_height(&g.items, EMPTY_GROUP) + GROUP_GAP;
    }
    h
}
/// Where a dragged pinned item lands: its target group and insertion index with the item itself left out.
pub fn drop_spot(groups: &[StartGroup], id: &str, tiles: &[(usize, String, Rect)], zones: &[(usize, Rect)], x: f32, y: f32) -> Option<(usize, usize)> {
    if let Some((g, tid, r)) = tiles.iter().find(|(_, _, r)| r.contains(x, y)) {
        if tid == id {
            return None;
        }
        let rest: Vec<&String> = groups.get(*g)?.items.iter().filter(|it| it.as_str() != id).collect();
        let pos = rest.iter().position(|it| it.as_str() == tid)?;
        let after = x >= r.cx();
        return Some((*g, if after { pos + 1 } else { pos }));
    }
    let (g, _) = zones.iter().find(|(_, r)| r.contains(x, y))?;
    let count = groups.get(*g)?.items.iter().filter(|it| it.as_str() != id).count();
    Some((*g, count))
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, bar: &Bar, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let pins = pinned_height(st, bar).min(30.0 + 3.0 * TILE);
    let recent = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = pins + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    (640.0, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(48.0);
    let gear = top.cut_right(40.0);
    ui.icon_button(gear.center(36.0, 36.0), g::SETTINGS, tr("Start and search"), Act::Open(What::Settings(Page::Search))).tip = Some(tr("Start and search").into());
    top.cut_right(8.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let list = pinned_height(st, ui.bar)
        + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
        + if listed(st).is_empty() { 0.0 } else { 34.0 + listed(st).len().div_ceil(COLS) as f32 * TILE };
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str, drag: bool) {
    if let Some(path) = id.strip_prefix(smooth_core::config::FOLDER_PIN) {
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| path.to_string());
        let q = r.inset(4.0, 3.0);
        let s = ui.spot(q, &name, 16.0, Act::Url(path.into()));
        s.alt = Act::Open(What::Menu(Menu::StartFolder(path.into())));
        if drag {
            s.drag = Some(id.to_string());
        }
        ui.picture(&IconRef::File(path.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
        ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
        return;
    }
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    let s = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    if drag {
        s.drag = Some(id.to_string());
    }
    let key = ui.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let mut head = a.cut_top(30.0);
    let add = ui.icon_button(head.cut_right(30.0).center(26.0, 26.0), g::ADD, tr("New group"), Act::StartGroupNew);
    add.tip = Some(tr("New group").into());
    ui.text(tr("Pinned"), head.inset(6.0, 0.0), 13.0, 600, c.dim);
    let groups = groups(st, ui.bar);
    let Some((first, rest)) = groups.split_first() else { return };
    if first.items.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in first.items.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id, true);
        }
    }
    for (idx, g) in rest.iter().enumerate() {
        let zone = rect(a.x, a.y, a.w, GROUP_HEAD + body_height(&g.items, EMPTY_GROUP));
        let s = ui.spot(zone, "", 0.0, Act::None);
        s.glow = None;
        s.drag = Some(format!("{GROUP_DRAG}{}", idx + 1));
        let mut h = a.cut_top(GROUP_HEAD);
        if st.field == Some(Field::StartGroup(idx)) {
            let r = rect(h.x + 4.0, h.y + 3.0, (h.w - 42.0).max(60.0), GROUP_HEAD - 6.0);
            ui.field(r, Field::StartGroup(idx), tr("Group name"), None, 13.0);
        } else {
            let title = if g.name.is_empty() { tr("Group") } else { g.name.as_str() };
            let r = h.inset(6.0, 0.0);
            let r = rect(r.x, r.y, (r.w - 34.0).max(20.0), r.h);
            let s = ui.spot(r, title, 10.0, Act::StartGroupEdit(idx));
            s.tip = Some(title.to_string());
            ui.text(title, r, 13.0, 600, c.dim);
        }
        let del = h.cut_right(30.0).center(26.0, 26.0);
        let s = ui.icon_button(del, g::CLOSE, tr("Remove group"), Act::StartGroupDelete(idx));
        s.tip = Some(tr("Remove group").into());
        if g.items.is_empty() {
            ui.center(tr("Drag items here"), a.cut_top(EMPTY_GROUP).inset(6.0, 0.0), 12.0, 400, c.faint);
        }
        for row in g.items.chunks(COLS) {
            for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
                tile(ui, r, id, true);
            }
        }
        a.cut_top(GROUP_GAP);
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in listed(st).chunks(COLS) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, &app.id, false);
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::{Bar, StartGroup};

    fn group(name: &str, items: &[&str]) -> StartGroup {
        StartGroup { name: name.into(), items: items.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn groups_include_the_default_pinned_items() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, chinese: false, accent: None };
        let mut st = State::new(Default::default(), look);
        st.taskbar_pins = vec!["a".into()];
        let mut bar = Bar { start_groups: vec![group("Work", &["b"])], ..Bar::default() };
        let gs = groups(&st, &bar);
        assert_eq!(gs[0].items, vec!["a"]);
        assert_eq!(gs[1].items, vec!["b"]);
        assert_eq!(pinned(&st, &bar), vec!["a", "b"]);
        set_groups(&mut bar, &[group("", &["c"]), group("Play", &["a", "b"])]);
        assert_eq!(bar.start_pins, Some(vec!["c".into()]));
        assert_eq!(bar.start_groups, vec![group("Play", &["a", "b"])]);
    }

    #[test]
    fn dropping_moves_items_between_groups_and_positions() {
        let gs = vec![group("", &["a", "b", "c"]), group("Work", &["d", "e"])];
        let r = |x, y| rect(x, y, 92.0, 92.0);
        let tiles = vec![(0, "a".into(), r(0.0, 0.0)), (0, "b".into(), r(92.0, 0.0)), (0, "c".into(), r(184.0, 0.0)), (1, "d".into(), r(0.0, 200.0)), (1, "e".into(), r(92.0, 200.0))];
        let zones = vec![(0, rect(0.0, 0.0, 276.0, 92.0)), (1, rect(0.0, 160.0, 276.0, 180.0))];
        // Left of a tile inserts before it, right of it after.
        assert_eq!(drop_spot(&gs, "b", &tiles, &zones, 10.0, 10.0), Some((0, 0)));
        assert_eq!(drop_spot(&gs, "a", &tiles, &zones, 150.0, 10.0), Some((0, 1)));
        // Dragging onto another group's tile moves the item there.
        assert_eq!(drop_spot(&gs, "c", &tiles, &zones, 20.0, 210.0), Some((1, 0)));
        // Dropping on empty space appends to that group.
        assert_eq!(drop_spot(&gs, "a", &tiles, &zones, 250.0, 260.0), Some((1, 2)));
        // Dropping on itself does nothing.
        assert_eq!(drop_spot(&gs, "d", &tiles, &zones, 20.0, 210.0), None);
    }
}
