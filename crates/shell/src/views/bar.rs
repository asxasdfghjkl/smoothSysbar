//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use crate::views::widgets::LockView;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Bar, BatteryCfg, Count, Detail, Home, Island, MeterShow, Number};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, tr, weekday_short};
use smooth_core::{rect, Rect};
use std::time::Instant;

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The bell and its gaps, at the start of every pill.
const BELL_LEAD: f32 = 14.0;
const BELL_W: f32 = 28.0;
const BELL_GAP: f32 = 10.0;
const BELL_PREFIX: f32 = BELL_LEAD + BELL_W + BELL_GAP;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

/// A piece of text in a resource island.
struct Run {
    text: String,
    like: String,
    size: f32,
    weight: u16,
    color: Color,
}
impl Run {
    fn new(text: impl Into<String>, like: &str, size: f32, weight: u16, color: Color) -> Self {
        Self { text: text.into(), like: like.into(), size, weight, color }
    }
    fn width(&self, sh: &Shared) -> f32 {
        let mut w = sh.measure(&self.text, self.size, self.weight, None).0;
        if !self.like.is_empty() {
            w = w.max(sh.measure(&self.like, self.size, self.weight, None).0);
        }
        w.ceil() + 1.0
    }
}
/// Which series a sparkline draws.
#[derive(Clone, Copy)]
enum Spark {
    Cpu,
    CpuTemp(f32),
    CpuPower(f32),
    GpuUsage(usize),
    GpuTemp(usize, f32),
    GpuMem(usize, f32),
    GpuPower(usize, f32),
    Mem,
    DiskFree(usize, f32),
    DiskBusy(usize, f32),
    NetDown(f32),
    NetUp(f32),
}
/// One resource value as it appears on an island: its number, its sparkline, or both.
struct Item {
    runs: Vec<Run>,
    spark: Option<(Spark, Color, f32)>,
}
impl Item {
    fn width(&self, sh: &Shared, spark_gap: f32) -> f32 {
        let text: f32 = self.runs.iter().map(|r| r.width(sh)).sum();
        let gap = if self.spark.is_some() && !self.runs.is_empty() { spark_gap } else { 0.0 };
        text + gap + self.spark.as_ref().map_or(0.0, |s| s.2)
    }
}
fn spark_w(primary: bool, compact: bool) -> f32 {
    match (primary, compact) {
        (true, false) => 52.0,
        (false, false) => 40.0,
        (true, true) => 26.0,
        (false, true) => 20.0,
    }
}
fn last30(mut h: Vec<f32>, fill: f32, copy_first: bool) -> Vec<f32> {
    if h.is_empty() {
        h.push(fill);
    }
    while h.len() < 30 {
        h.insert(0, if copy_first { h[0] } else { fill });
    }
    h[h.len() - 30..].to_vec()
}
fn spark_history(st: &State, kind: Spark) -> Vec<f32> {
    match kind {
        Spark::Cpu => last30(st.cpu.iter().copied().collect(), 0.0, false),
        Spark::CpuTemp(t) => {
            let h: Vec<f32> = st.cpu_temp.iter().map(|x| (x / 100.0).clamp(0.0, 1.0)).collect();
            last30(h, (t / 100.0).clamp(0.0, 1.0), true)
        }
        Spark::CpuPower(w) => {
            let peak = st.cpu_power.iter().copied().fold(100.0f32, f32::max) * 1.1;
            let h: Vec<f32> = st.cpu_power.iter().map(|x| (x / peak).clamp(0.0, 1.0)).collect();
            last30(h, (w / peak).clamp(0.0, 1.0), true)
        }
        Spark::GpuUsage(i) => {
            let h: Vec<f32> = st.gpu_usage.get(i).map(|q| q.iter().copied().collect()).unwrap_or_default();
            last30(h, 0.0, false)
        }
        Spark::GpuTemp(i, t) => {
            let h: Vec<f32> = st.gpu_temp.get(i).map(|q| q.iter().map(|x| (x / 100.0).clamp(0.0, 1.0)).collect()).unwrap_or_default();
            last30(h, (t / 100.0).clamp(0.0, 1.0), true)
        }
        Spark::GpuMem(i, f) => {
            let h: Vec<f32> = st.gpu_mem.get(i).map(|q| q.iter().copied().collect()).unwrap_or_default();
            last30(h, f.clamp(0.0, 1.0), true)
        }
        Spark::GpuPower(i, w) => {
            let peak = st.gpu_power.get(i).into_iter().flatten().copied().fold(100.0f32, f32::max) * 1.1;
            let h: Vec<f32> = st.gpu_power.get(i).map(|q| q.iter().map(|x| (x / peak).clamp(0.0, 1.0)).collect()).unwrap_or_default();
            last30(h, (w / peak).clamp(0.0, 1.0), true)
        }
        Spark::Mem => last30(st.mem_usage.iter().copied().collect(), 0.0, false),
        Spark::DiskFree(i, f) => {
            let h: Vec<f32> = st.disk_free.get(i).map(|q| q.iter().copied().collect()).unwrap_or_default();
            last30(h, f.clamp(0.0, 1.0), true)
        }
        Spark::DiskBusy(i, f) => {
            let h: Vec<f32> = st.disk_busy.get(i).map(|q| q.iter().copied().collect()).unwrap_or_default();
            last30(h, f.clamp(0.0, 1.0), true)
        }
        Spark::NetDown(v) => {
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            let h: Vec<f32> = st.traffic.iter().map(|t| (t.0 / peak).clamp(0.0, 1.0)).collect();
            last30(h, (v / peak).clamp(0.0, 1.0), false)
        }
        Spark::NetUp(v) => {
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            let h: Vec<f32> = st.traffic.iter().map(|t| (t.1 / peak).clamp(0.0, 1.0)).collect();
            last30(h, (v / peak).clamp(0.0, 1.0), false)
        }
    }
}
fn draw_spark(p: &smooth_compose::Painter, r: Rect, st: &State, kind: Spark, col: Color) {
    let h = spark_history(st, kind);
    p.chart(r, &h[h.len() - 30..], 1.6, col, true);
}
/// Inline resource values, one after another in a single row.
fn row(f: &mut Flow, items: &[Item], gap: f32, spark_gap: f32) {
    if items.is_empty() {
        return;
    }
    let widths: Vec<f32> = items.iter().map(|i| i.width(f.sh, spark_gap)).collect();
    let w = widths.iter().sum::<f32>() + gap * (items.len() - 1) as f32;
    f.add(w, |ui, r| {
        let mut x = r.x;
        for (item, iw) in items.iter().zip(&widths) {
            let mut rx = x;
            for run in &item.runs {
                let rw = run.width(ui.p.shared());
                ui.text(&run.text, rect(rx, r.y, rw, r.h), run.size, run.weight, run.color);
                rx += rw;
            }
            if let Some((kind, col, cw)) = item.spark {
                let cx = rx + if item.runs.is_empty() { 0.0 } else { spark_gap };
                draw_spark(ui.p, rect(cx, r.y + 11.0, cw, r.h - 22.0), ui.st, kind, col);
            }
            x += iw + gap;
        }
    });
}
/// Compact resource values: each value is a block of small text and/or a half-width chart,
/// split evenly over two parallel rows, each flowing left to right.
fn two_rows(f: &mut Flow, items: &[Item], gap: f32, spark_gap: f32) {
    if items.is_empty() {
        return;
    }
    let split = items.len().div_ceil(2);
    let rows = [&items[..split], &items[split..]];
    let widths: Vec<Vec<f32>> = rows.iter().map(|row| row.iter().map(|i| i.width(f.sh, spark_gap)).collect()).collect();
    let row_w = |ws: &[f32]| ws.iter().sum::<f32>() + gap * ws.len().saturating_sub(1) as f32;
    let w = row_w(&widths[0]).max(row_w(&widths[1]));
    let single = items.len() == 1;
    f.add(w, |ui, r| {
        for (ri, row) in rows.iter().enumerate() {
            let (ty, cy) = if single {
                (11.5, 13.5)
            } else if ri == 0 {
                (2.0, 4.0)
            } else {
                (21.0, 23.0)
            };
            let mut x = r.x;
            for (item, iw) in row.iter().zip(&widths[ri]) {
                let mut rx = x;
                for run in &item.runs {
                    let rw = run.width(ui.p.shared());
                    ui.text(&run.text, rect(rx, r.y + ty, rw, 17.0), run.size, run.weight, run.color);
                    rx += rw;
                }
                if let Some((kind, col, cw)) = item.spark {
                    let cx = rx + if item.runs.is_empty() { 0.0 } else { spark_gap };
                    draw_spark(ui.p, rect(cx, r.y + cy, cw, 13.0), ui.st, kind, col);
                }
                x += iw + gap;
            }
        }
    });
}
/// Device battery items in compact mode: several devices split evenly over two parallel rows
/// of smaller text, each flowing left to right.
fn battery_compact(f: &mut Flow, devices: &[&smooth_core::battery::Device], battery: &BatteryCfg, st: &State, monitor: isize) {
    let c = f.c;
    const ICON: f32 = 17.0;
    const GAP: f32 = 10.0;
    let run_w = |sh: &Shared, s: &str, size: f32, weight: u16| sh.measure(s, size, weight, None).0.ceil() + 1.0;
    let item_w = |sh: &Shared, d: &smooth_core::battery::Device| {
        let name = crate::views::widgets::hub_name(st, monitor, d);
        let mut w = ICON;
        if !battery.hide_names && !name.is_empty() {
            w += 4.0 + run_w(sh, name, 11.5, 600);
        }
        if d.charging {
            w += 2.0 + 9.0;
        }
        let pct = format!("{}%", d.reading().unwrap_or(0));
        w += 4.0 + run_w(sh, &pct, 11.5, 600).max(run_w(sh, "100%", 11.5, 600));
        if battery.show_profile && !d.config.is_empty() {
            w += 3.0 + run_w(sh, "·", 10.5, 400) + 3.0 + run_w(sh, &d.config, 10.5, 400);
        }
        w
    };
    let split = devices.len().div_ceil(2);
    let rows = [&devices[..split], &devices[split..]];
    let widths: Vec<Vec<f32>> = rows.iter().map(|row| row.iter().map(|d| item_w(f.sh, d)).collect()).collect();
    let row_w = |ws: &[f32]| ws.iter().sum::<f32>() + GAP * ws.len().saturating_sub(1) as f32;
    let w = row_w(&widths[0]).max(row_w(&widths[1]));
    f.add(w, |ui, r| {
        for (ri, row) in rows.iter().enumerate() {
            let y = r.y + if ri == 0 { 2.0 } else { 21.0 };
            let mut x = r.x;
            for (d, iw) in row.iter().zip(&widths[ri]) {
                let level = d.reading();
                let low = d.low();
                let col = if low { c.bad } else { c.text };
                let sh = ui.p.shared();
                let choice = battery.icons.get(&d.id).map(|s| s.as_str()).filter(|s| !s.is_empty());
                match choice.filter(|s| s.contains(":\\")) {
                    Some(path) => ui.picture(&IconRef::File(path.to_string()), rect(x, y, ICON, 17.0).center(15.0, 15.0)),
                    None => ui.p.icon(crate::views::widgets::hub_icon_glyph(&d.kind, choice), rect(x, y, ICON, 17.0), 13.0, if low { c.bad } else { c.dim }),
                }
                let mut rx = x + ICON;
                let name = crate::views::widgets::hub_name(ui.st, monitor, d);
                if !battery.hide_names && !name.is_empty() {
                    rx += 4.0;
                    let nw = run_w(sh, name, 11.5, 600);
                    ui.text(name, rect(rx, y, nw, 17.0), 11.5, 600, col);
                    rx += nw;
                }
                if d.charging {
                    rx += 2.0;
                    bolt(ui.p, rect(rx, y + 2.0, 9.0, 13.0), c.warn);
                    rx += 9.0;
                }
                rx += 4.0;
                let pct = format!("{}%", level.unwrap_or(0));
                let pw = run_w(sh, &pct, 11.5, 600).max(run_w(sh, "100%", 11.5, 600));
                ui.text(&pct, rect(rx, y, pw, 17.0), 11.5, 600, col);
                rx += pw;
                if battery.show_profile && !d.config.is_empty() {
                    rx += 3.0;
                    let dw = run_w(sh, "·", 10.5, 400);
                    ui.text("·", rect(rx, y, dw, 17.0), 10.5, 400, c.faint);
                    rx += dw + 3.0;
                    let cw = run_w(sh, &d.config, 10.5, 400);
                    ui.text(&d.config, rect(rx, y, cw, 17.0), 10.5, 400, c.dim);
                }
                x += iw + GAP;
            }
        }
    });
}
pub fn tray_shown(st: &State, i: usize) -> bool {
    st.tray.get(i).is_some_and(|t| !t.hidden && !t.of_windows() && t.image.is_some())
}
/// Tray icons in the order saved for this bar; keys not in it keep the taskbar's order.
pub fn ordered_tray(st: &State, bar: &Bar, icons: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let mut v: Vec<usize> = icons.into_iter().collect();
    v.sort_by_key(|i| st.tray_keys.get(*i).and_then(|k| bar.tray_order.iter().position(|x| x == k)).unwrap_or(usize::MAX));
    v
}
/// Every visible tray icon's key in the saved order.
pub fn tray_keys_in_order(st: &State, bar: &Bar) -> Vec<String> {
    ordered_tray(st, bar, (0..st.tray.len()).filter(|i| tray_shown(st, *i))).into_iter().filter_map(|i| st.tray_keys.get(i).filter(|k| !k.is_empty()).cloned()).collect()
}
/// Tray icons pinned to the bar's System tray island. With no pins, all show there.
pub fn pinned_tray(st: &State, bar: &Bar) -> Vec<usize> {
    ordered_tray(
        st,
        bar,
        st.tray.iter().enumerate().filter(|(i, _)| tray_shown(st, *i)).filter(|(i, _)| bar.tray_pins.is_empty() || st.tray_keys.get(*i).is_some_and(|k| bar.tray_pins.contains(k))).map(|(i, _)| i),
    )
}
/// Tray icons that are not pinned to the bar; with no pins there are none.
pub fn unpinned_tray(st: &State, bar: &Bar) -> Vec<usize> {
    if bar.tray_pins.is_empty() {
        return vec![];
    }
    ordered_tray(st, bar, st.tray.iter().enumerate().filter(|(i, _)| tray_shown(st, *i)).filter(|(i, _)| !st.tray_keys.get(*i).is_some_and(|k| bar.tray_pins.contains(k))).map(|(i, _)| i))
}

pub fn size(st: &State, bar: &Bar, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st, st.home_at(ctx.monitor)) } else { H };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, bar, ctx, i);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State, home: &Home) -> f32 {
    match st.pill(home) {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h, bar) = (ui.st, ui.ctx, ui.c, ui.p.area().h, ui.bar);
    let home = st.home_at(ctx.monitor);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, home, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar(Some(i))));
        s.detail = detail(st, ctx.monitor, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill(home) == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = (i == Island::Ai && st.ai_at(ctx.monitor).detail == Detail::Rings).then(|| s.detail.clone());
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, bar, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, monitor: isize, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Pill => format!("{}: {}", tr("Notifications"), st.unread()),
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Gpu => {
            if s.gpus.is_empty() {
                tr("No GPU").into()
            } else {
                s.gpus
                    .iter()
                    .map(|g| {
                        let mut text = format!("{} {}", g.name, percent(g.usage));
                        if let Some(t) = g.temp {
                            text += &format!(", {t:.0}°C");
                        }
                        if g.memory_total > 0 {
                            text += &format!(", {}", vram_text(g, st.gpu_at(monitor).island.vram));
                        }
                        if let Some(w) = g.power {
                            text += &format!(", {w:.0} W");
                        }
                        text
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            }
        }
        Island::Disk => {
            let view = &st.disk_at(monitor).island;
            s.disks.first().map_or(String::new(), |d| {
                let mut parts = vec![];
                if view.free.number() {
                    parts.push(format!("{}: {} {}", d.letter, bytes(d.free), tr("free")));
                }
                if view.active.number() {
                    parts.push(format!("{}: {} {}", d.letter, percent(d.busy), tr("active")));
                }
                parts.join(", ")
            })
        }
        Island::Network => format!("{} {}, {} {}", tr("Upload"), speed(s.up), tr("Download"), speed(s.down)),
        Island::Ai => {
            let ai = st.ai_at(monitor);
            let all: Vec<_> = on_bar(st, monitor).into_iter().map(|(p, w)| format!("{} {}", bar_name(ai, p, &w), percent(ai.shown(w.used / 100.0)))).collect();
            let what = if ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Battery => {
            let battery = st.battery_at(monitor);
            match &st.hub {
                None => tr("Battery Hub is not running").into(),
                Some(snap) => match snap.lowest(&battery.hidden) {
                    Some(d) => {
                        let name = crate::views::widgets::hub_name(st, monitor, d);
                        let level = d.reading().unwrap_or(0);
                        if name.is_empty() {
                            format!("{level}%")
                        } else {
                            format!("{name} {level}%")
                        }
                    }
                    None if snap.ordered(&battery.hidden).is_empty() => tr("No devices").into(),
                    None => tr("No readings").into(),
                },
            }
        }
        Island::DynamicLock => {
            let now = Instant::now();
            let view = crate::views::widgets::lock_view(st, now);
            let name = if st.cfg.lock.name.is_empty() { tr("No phone chosen") } else { st.cfg.lock.name.as_str() };
            match view {
                LockView::Disabled => format!("{}: {}", name, tr("Off")),
                LockView::NoDevice => tr("Choose your phone in settings").to_string(),
                LockView::RadioOff => tr("Bluetooth is off or unavailable").to_string(),
                LockView::Error => tr("Could not check the phone").to_string(),
                LockView::Paused => match st.lock.paused_remaining(now) {
                    Some(d) => format!("{}: {} {}", tr("Paused"), name, smooth_core::date::span(d.as_secs() as i64)),
                    None => format!("{}: {}", tr("Paused"), name),
                },
                LockView::Searching => format!("{}: {}", name, tr("Searching")),
                LockView::Present => format!("{}: {}", name, tr("Connected")),
                LockView::Lost => match st.lock.remaining(now, st.cfg.lock.absent_secs) {
                    Some(d) if !d.is_zero() => format!("{}: {}", tr("Locking in"), smooth_core::date::span(d.as_secs().max(1) as i64)),
                    _ => format!("{}: {}", name, tr("No signal")),
                },
            }
        }
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, home: &Home, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill(home) {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Gpu => w("Graphics"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Battery => w("Device battery"),
        Island::DynamicLock => Some((tr("Dynamic lock").to_string(), Act::LockClick)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limits that stand for it.
fn on_bar(st: &State, monitor: isize) -> Vec<(&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let ai = st.ai_at(monitor);
    let seats = smooth_core::usage::seats(ai, &st.accounts);
    let now = utc(st);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).flat_map(|(p, _)| p.picked(&ai.numbers, now).into_iter().map(move |w| (p, w))).collect()
}
/// An account's name on the bar, with the limit it stands for when that is not simply the fullest.
fn bar_name(cfg: &Ai, p: &smooth_core::usage::Plan, w: &smooth_core::usage::Window) -> String {
    if cfg.detail == Detail::Labels || cfg.numbers.iter().any(|n| *n != Number::Fullest) {
        format!("{} {}", p.name, crate::views::widgets::window_name(w))
    } else {
        p.name.clone()
    }
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

/// GPU memory in one shared unit: `12GB`, `15GB` or `12/15GB`.
pub fn vram_text(gpu: &smooth_platform::stats::Gpu, mode: smooth_core::config::VramShow) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * MB;
    const TB: f64 = 1024.0 * GB;
    let (unit, div) = if gpu.memory_total as f64 >= TB {
        ("TB", TB)
    } else if gpu.memory_total as f64 >= GB {
        ("GB", GB)
    } else {
        ("MB", MB)
    };
    let number = |v: u64| format!("{:.0}", v as f64 / div);
    match mode {
        smooth_core::config::VramShow::Used => format!("{}{unit}", number(gpu.memory_used)),
        smooth_core::config::VramShow::Total => format!("{}{unit}", number(gpu.memory_total)),
        smooth_core::config::VramShow::UsedTotal => format!("{}/{}{unit}", number(gpu.memory_used), number(gpu.memory_total)),
    }
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, monitor: isize, t: f32) -> String {
    let t = if st.weather_cfg_at(monitor).units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}
/// A solid lightning bolt in `r`; the font's own is only an outline.
fn bolt(p: &smooth_compose::Painter, r: Rect, col: Color) {
    const SHAPE: [(f32, f32); 6] = [(0.68, 0.0), (0.18, 0.55), (0.47, 0.55), (0.30, 1.0), (0.84, 0.43), (0.55, 0.43)];
    let pts: Vec<(f32, f32)> = SHAPE.iter().map(|(x, y)| (r.x + x * r.w, r.y + y * r.h)).collect();
    p.polygon(&pts, col);
}

fn island(f: &mut Flow, st: &State, bar: &Bar, ctx: Ctx, i: Island) {
    let c = f.c;
    let monitor = ctx.monitor;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, ctx.monitor),
        Island::Apps => return apps(f, st, bar, ctx),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar(Some(Island::Status))));
                    s.detail = detail;
                }
            };
            if let Some(w) = st.weather_at(monitor) {
                chunk(f, tr("Weather"), degrees(st, monitor, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, monitor, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Time"), now, Act::Toggle(What::Time), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let view = &st.memory_at(monitor).island;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            let compact = view.compact;
            let (size, weight) = if compact { (11.5, 600) } else { (13.0, 600) };
            let mut items: Vec<Item> = vec![];
            if view.percent != MeterShow::Off {
                let runs = if view.percent.number() { vec![Run::new(percent(v), "88%", size, weight, c.text)] } else { vec![] };
                let spark = view.percent.chart().then_some((Spark::Mem, load_color(&c, v), spark_w(true, compact)));
                items.push(Item { runs, spark });
            }
            for (show, text) in [(view.used, bytes(s.mem_used)), (view.total, bytes(s.mem_total))] {
                if show == MeterShow::Off {
                    continue;
                }
                let runs = if show.number() { vec![Run::new(text, "", if compact { 11.5 } else { 12.5 }, if compact { 600 } else { 400 }, c.dim)] } else { vec![] };
                let spark = show.chart().then_some((Spark::Mem, load_color(&c, v), spark_w(false, compact)));
                items.push(Item { runs, spark });
            }
            if !items.is_empty() {
                f.gap(8.0);
                if compact {
                    two_rows(f, &items, 8.0, 4.0);
                } else {
                    row(f, &items, 10.0, 6.0);
                }
            }
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            let view = &st.cpu_at(monitor).island;
            let compact = view.compact;
            let (size, weight) = if compact { (11.5, 600) } else { (13.0, 600) };
            let mut items: Vec<Item> = vec![];
            if view.usage != MeterShow::Off {
                let runs = if view.usage.number() { vec![Run::new(percent(v), "88%", size, weight, c.text)] } else { vec![] };
                let spark = view.usage.chart().then_some((Spark::Cpu, load_color(&c, v), spark_w(true, compact)));
                items.push(Item { runs, spark });
            }
            if view.temp != MeterShow::Off {
                if let Some(t) = st.stats.temp {
                    let col = if t >= 85.0 {
                        c.bad
                    } else if t >= 70.0 {
                        c.warn
                    } else {
                        c.text
                    };
                    let runs = if view.temp.number() { vec![Run::new(format!("{t:.0}°C"), "88°C", size, weight, col)] } else { vec![] };
                    let col = if t >= 70.0 { col } else { c.accent };
                    let spark = view.temp.chart().then_some((Spark::CpuTemp(t), col, spark_w(false, compact)));
                    items.push(Item { runs, spark });
                }
            }
            if view.power != MeterShow::Off {
                if let Some(w) = st.stats.power {
                    let runs = if view.power.number() { vec![Run::new(format!("{w:.0} W"), "188 W", size, weight, c.text)] } else { vec![] };
                    let spark = view.power.chart().then_some((Spark::CpuPower(w), c.accent, spark_w(false, compact)));
                    items.push(Item { runs, spark });
                }
            }
            f.icon(g::CPU, 15.0, c.dim);
            if !items.is_empty() {
                f.gap(7.0);
                if compact {
                    two_rows(f, &items, 8.0, 4.0);
                } else {
                    row(f, &items, 10.0, 6.0);
                }
            }
        }
        Island::Gpu => {
            let view = &st.gpu_at(monitor).island;
            f.add(17.0, |ui, r| gpu_icon(ui.p, r.center(15.0, 15.0), c.dim));
            let busiest = st.stats.gpus.iter().enumerate().max_by(|a, b| a.1.usage.total_cmp(&b.1.usage).then_with(|| b.0.cmp(&a.0)));
            if let Some((index, g)) = busiest {
                let compact = view.compact;
                let (size, weight) = if compact { (11.5, 600) } else { (13.0, 600) };
                let mut items: Vec<Item> = vec![];
                if view.usage != MeterShow::Off {
                    let runs = if view.usage.number() { vec![Run::new(percent(g.usage), "88%", size, weight, c.text)] } else { vec![] };
                    let spark = view.usage.chart().then_some((Spark::GpuUsage(index), load_color(&c, g.usage), spark_w(true, compact)));
                    items.push(Item { runs, spark });
                }
                if view.temp != MeterShow::Off {
                    if let Some(t) = g.temp {
                        let col = if t >= 85.0 {
                            c.bad
                        } else if t >= 70.0 {
                            c.warn
                        } else {
                            c.text
                        };
                        let runs = if view.temp.number() { vec![Run::new(format!("{t:.0}°C"), "88°C", size, weight, col)] } else { vec![] };
                        let col = if t >= 70.0 { col } else { c.accent };
                        let spark = view.temp.chart().then_some((Spark::GpuTemp(index, t), col, spark_w(false, compact)));
                        items.push(Item { runs, spark });
                    }
                }
                if view.memory != MeterShow::Off && g.memory_total > 0 {
                    let frac = g.memory_used as f32 / g.memory_total as f32;
                    let runs = if view.memory.number() { vec![Run::new(vram_text(g, view.vram), "", if compact { 11.5 } else { 12.5 }, if compact { 600 } else { 400 }, c.dim)] } else { vec![] };
                    let spark = view.memory.chart().then_some((Spark::GpuMem(index, frac), load_color(&c, frac), spark_w(false, compact)));
                    items.push(Item { runs, spark });
                }
                if view.power != MeterShow::Off {
                    if let Some(w) = g.power {
                        let runs = if view.power.number() { vec![Run::new(format!("{w:.0} W"), "188 W", size, weight, c.text)] } else { vec![] };
                        let spark = view.power.chart().then_some((Spark::GpuPower(index, w), c.accent, spark_w(false, compact)));
                        items.push(Item { runs, spark });
                    }
                }
                if !items.is_empty() {
                    f.gap(7.0);
                    if compact {
                        two_rows(f, &items, 8.0, 4.0);
                    } else {
                        row(f, &items, 10.0, 6.0);
                    }
                }
            } else {
                f.gap(7.0);
                f.text(tr("No GPU"), 12.5, 400, c.dim);
            }
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            let view = &st.disk_at(monitor).island;
            let compact = view.compact;
            let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            gauge(f, v, g::DISK);
            let (size, weight) = if compact { (11.5, 600) } else { (13.0, 600) };
            let mut items: Vec<Item> = vec![];
            if view.free != MeterShow::Off {
                let frac = if d.total > 0 { d.free as f32 / d.total as f32 } else { 0.0 };
                let mut runs = vec![];
                if view.free.number() {
                    runs.push(Run::new(bytes(d.free), "", size, weight, c.text));
                    runs.push(Run::new(" ", "", 12.5, 400, c.dim));
                    runs.push(Run::new(tr("free"), "", 12.5, 400, c.dim));
                }
                let spark = view.free.chart().then_some((Spark::DiskFree(0, frac), c.good, spark_w(false, compact)));
                items.push(Item { runs, spark });
            }
            if view.active != MeterShow::Off {
                let runs = if view.active.number() { vec![Run::new(percent(d.busy), "88%", size, weight, c.text)] } else { vec![] };
                let spark = view.active.chart().then_some((Spark::DiskBusy(0, d.busy), load_color(&c, d.busy), spark_w(false, compact)));
                items.push(Item { runs, spark });
            }
            if !items.is_empty() {
                f.gap(8.0);
                if compact {
                    two_rows(f, &items, 8.0, 4.0);
                } else {
                    row(f, &items, 10.0, 6.0);
                }
            }
        }
        Island::Network => {
            let view = &st.network_at(monitor).island;
            let compact = view.compact;
            let (size, weight) = if compact { (11.5, 600) } else { (13.0, 600) };
            let mut items: Vec<Item> = vec![];
            for (glyph, show, value, kind, col) in
                [('↑', view.up, st.stats.up, Spark::NetUp(st.stats.up as f32), c.good), ('↓', view.down, st.stats.down, Spark::NetDown(st.stats.down as f32), c.accent)]
            {
                if show == MeterShow::Off {
                    continue;
                }
                let mut runs = vec![Run::new(glyph.to_string(), "", size, weight, c.accent)];
                if show.number() {
                    runs.push(Run::new(" ", "", 12.5, 400, c.text));
                    runs.push(Run::new(speed(value), "88.8 MB/s", if compact { 11.5 } else { 12.5 }, if compact { 600 } else { 400 }, c.text));
                }
                let spark = show.chart().then_some((kind, col, spark_w(false, compact)));
                items.push(Item { runs, spark });
            }
            if compact {
                two_rows(f, &items, 8.0, 4.0);
            } else {
                row(f, &items, 10.0, 6.0);
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = st.ai_at(monitor);
            if cfg.detail == Detail::Labels {
                let items = on_bar(st, monitor);
                let mut accounts: Vec<&str> = vec![];
                for (p, _) in &items {
                    if !accounts.contains(&p.id.as_str()) {
                        accounts.push(&p.id);
                    }
                }
                for (i, (p, w)) in items.into_iter().enumerate() {
                    let v = w.used / 100.0;
                    if i > 0 {
                        f.gap(5.0);
                        f.text("/", 12.0, 400, c.faint);
                        f.gap(5.0);
                    }
                    any = true;
                    if accounts.len() > 1 {
                        f.text(&p.name, 12.5, 400, c.dim);
                        f.gap(4.0);
                    }
                    f.text(&crate::views::widgets::window_tag(&w), 12.5, 400, c.dim);
                    f.gap(5.0);
                    let shown = cfg.shown(v);
                    let col = if v > 0.8 { load_color(&c, v) } else { c.text };
                    f.sized(&percent(shown), "88%", 13.0, 600, col);
                }
                if any {
                    f.gap(14.0);
                    return;
                }
            }
            if cfg.detail == Detail::Rings && !on_bar(st, monitor).is_empty() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st, monitor).into_iter().take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st, monitor) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&bar_name(cfg, p, &w), 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let github = st.github_at(monitor);
            let today = github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        Island::Battery => {
            let battery = st.battery_at(monitor);
            let hidden = &battery.hidden;
            let listed: Vec<&smooth_core::battery::Device> = match &st.hub {
                None => vec![],
                Some(snap) if battery.all_on_bar => snap.ordered(hidden).into_iter().filter(|d| d.reading().is_some()).collect(),
                Some(snap) => snap.lowest(hidden).into_iter().collect(),
            };
            if listed.is_empty() {
                f.icon(g::BATTERY[10], 17.0, c.faint);
            } else if battery.compact && listed.len() > 1 {
                f.gap(2.0);
                battery_compact(f, &listed, battery, st, monitor);
                f.gap(2.0);
            } else {
                for (n, d) in listed.iter().enumerate() {
                    if n > 0 {
                        f.gap(12.0);
                    }
                    let level = d.reading();
                    let low = d.low();
                    let col = if low { c.bad } else { c.text };
                    let choice = battery.icons.get(&d.id).map(|s| s.as_str()).filter(|s| !s.is_empty());
                    match choice.filter(|s| s.contains(":\\")) {
                        Some(path) => {
                            let path = path.to_string();
                            f.add(20.0, |ui, r| ui.picture(&IconRef::File(path), r.center(18.0, 18.0)));
                        }
                        None => f.icon(crate::views::widgets::hub_icon_glyph(&d.kind, choice), 16.0, if low { c.bad } else { c.dim }),
                    }
                    let name = crate::views::widgets::hub_name(st, monitor, d);
                    f.gap(if battery.hide_names || name.is_empty() { 5.0 } else { 6.0 });
                    if !battery.hide_names && !name.is_empty() {
                        f.text(name, 13.0, 600, col);
                        f.gap(6.0);
                    }
                    if d.charging {
                        f.add(11.0, |ui, r| bolt(ui.p, r.center(10.0, 13.0), c.warn));
                        f.gap(4.0);
                    }
                    f.sized(&format!("{}%", level.unwrap_or(0)), "100%", 13.0, 600, col);
                    if battery.show_profile && !d.config.is_empty() {
                        f.gap(5.0);
                        f.text("·", 12.0, 400, c.faint);
                        f.gap(5.0);
                        f.text(&d.config, 12.0, 400, c.dim);
                    }
                }
            }
        }
        Island::DynamicLock => {
            let now = Instant::now();
            let view = crate::views::widgets::lock_view(st, now);
            let signal = crate::views::widgets::lock_signal(st);
            let (text, col) = match view {
                LockView::Disabled => (tr("Off").to_string(), c.dim),
                LockView::NoDevice => (tr("Not set").to_string(), c.dim),
                LockView::RadioOff => (tr("Bluetooth off").to_string(), c.dim),
                LockView::Error => (tr("Unavailable").to_string(), c.warn),
                LockView::Paused => {
                    let text = st.lock.paused_remaining(now).map_or_else(|| tr("Paused").to_string(), |d| format!("{} {}", tr("Paused"), smooth_core::date::span(d.as_secs() as i64)));
                    (text, c.warn)
                }
                LockView::Searching => (tr("Searching").to_string(), c.dim),
                LockView::Present => (tr("Connected").to_string(), c.text),
                LockView::Lost => {
                    let text = st.lock.remaining(now, st.cfg.lock.absent_secs).map_or_else(|| tr("No signal").to_string(), |d| format!("{}s", d.as_secs().max(1)));
                    (text, c.warn)
                }
            };
            f.icon(
                g::PHONE,
                15.0,
                match signal {
                    Some(true) => c.good,
                    Some(false) => c.warn,
                    None => c.dim,
                },
            );
            f.gap(6.0);
            f.text(&text, 13.0, 600, col);
        }
        Island::Tray => {
            for i in pinned_tray(st, bar) {
                let t = &st.tray[i];
                let tip = if t.tip.is_empty() { tr("App in the background").to_string() } else { t.tip.replace(['\r', '\n'], " ") };
                f.gap(4.0);
                f.add(26.0, |ui, r| {
                    let q = r.center(22.0, 22.0);
                    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
                    s.alt = Act::TrayMenu(i);
                    s.tip = Some(tip.clone());
                    s.drag = st.tray_keys.get(i).filter(|k| !k.is_empty()).cloned();
                    let key = format!("tray:{i}");
                    s.pic = Some(key.clone());
                    let draw = match st.icon(&key) {
                        Some(b) => Drawn::Icon(b, 1.0),
                        None => Drawn::Letter(String::new()),
                    };
                    ui.out.sprites.push(Sprite { key, r: q, draw, magnify: false });
                });
                f.gap(2.0);
            }
            if bar.tray_all && !unpinned_tray(st, bar).is_empty() {
                f.gap(4.0);
                f.add(26.0, |ui, r| {
                    let q = r.center(22.0, 22.0);
                    let s = ui.spot(q, tr("Show all items"), 11.0, Act::Toggle(What::Widget(Island::Tray)));
                    s.tip = Some(tr("Show all items").into());
                    ui.p.icon(g::MORE, q, 15.0, c.dim);
                });
                f.gap(2.0);
            }
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, bar: &Bar, ctx: Ctx) {
    let c = f.c;
    let icon = bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX);
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::WinX));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", "個視窗")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(BELL_PREFIX + SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// The bell at the start of every pill, with how many notifications wait inside it.
fn bell(f: &mut Flow, st: &State) {
    let c = f.c;
    let n = st.unread();
    let text = if n > 99 { "99+".to_string() } else { n.to_string() };
    let (icon_col, ink) = if n > 0 { (c.accent, c.on_accent) } else { (c.dim, c.solid) };
    f.add(BELL_W, |ui, r| {
        ui.p.icon(g::BELL_SOLID, r.center(22.0, 22.0), 21.0, icon_col);
        let size = match text.len() {
            1 => 10.5,
            2 => 9.0,
            _ => 7.5,
        };
        ui.center(&text, rect(r.cx() - 12.0, r.cy() - 9.0, 24.0, 14.0), size, 700, ink);
    });
}

fn pill(f: &mut Flow, st: &State, monitor: isize) {
    let c = f.c;
    let home = st.home_at(monitor);
    f.gap(BELL_LEAD);
    bell(f, st);
    f.gap(BELL_GAP);
    match st.pill(home) {
        Pill::Idle => {
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", "個 AI 代理正在等你"),
                _ => plural(n, "agent at work", "agents at work", "個 AI 代理工作中"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events_at(st.main)[i];
            let min = (e.start - st.now + 59) / 60;
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} min", tr("in")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
    #[test]
    fn battery_profile_width_does_not_depend_on_device_names() {
        use smooth_compose::Gfx;
        use smooth_core::battery::{Device, Snapshot};
        let look = || smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, chinese: false, accent: None };
        let device = |id: &str, config: &str| Device {
            id: id.into(),
            name: "Mouse".into(),
            level: Some(80),
            charging: false,
            online: true,
            kind: "mouse".into(),
            source: "test".into(),
            connection: "wired".into(),
            approx: String::new(),
            updated_at: 0,
            low_battery: 20,
            config: config.into(),
        };
        let width = |hide_names: bool, compact: bool, config: &str| {
            let mut st = State::new(Default::default(), look());
            st.cfg.battery.hide_names = hide_names;
            st.cfg.battery.show_profile = true;
            st.cfg.battery.all_on_bar = true;
            st.cfg.battery.compact = compact;
            st.hub = Some(Snapshot { version: 1, generated_at: 0, devices: vec![device("a", config), device("b", config)] });
            let sh = Gfx::fonts().unwrap();
            let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
            size(&st, &st.cfg.bar, &sh, ctx, Island::Battery).0
        };
        for compact in [false, true] {
            for hide_names in [false, true] {
                assert!(width(hide_names, compact, "Work") > width(hide_names, compact, ""), "compact={compact} hide_names={hide_names}");
            }
        }
    }
}
