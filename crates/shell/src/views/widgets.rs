//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::battery::Device as HubDevice;
use smooth_core::config::{Count, Island, MeterShow, Number, Seat};
use smooth_core::date::{minutes, span, Date, DAY};
use smooth_core::i18n::{capital, plural, tr, weekday, weekday_short};
use smooth_core::lock::Phase as LockPhase;
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::wins::Win;
use std::rc::Rc;
use std::time::Instant;

const PAD: f32 = 18.0;
const TOP: usize = 6;
/// The slot left behind by a tray icon while it is being dragged in the System tray panel.
const TRAY_PLACEHOLDER: &str = "tray-placeholder";
/// The tray icon following the pointer during that drag.
pub const TRAY_GHOST: &str = "tray-ghost";
/// The quick choices of limits at the top of the AI panel.
const CHECKS: f32 = 38.0;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 376.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, ctx.monitor, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory => (340.0, memory_height(st, ctx.monitor).min(max)),
            Island::Cpu => (340.0, cpu_height(st, ctx.monitor).min(max)),
            Island::Gpu => (360.0, gpu_height(st, ctx.monitor).min(max)),
            Island::Network => (340.0, network_height(st, ctx.monitor).min(max)),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * disk_card_height(&st.disk_at(ctx.monitor).panel) + 40.0),
            Island::Ai => (404.0, (PAD * 2.0 + 34.0 + if plans(st, ctx.monitor).next().is_none() { 210.0 } else { CHECKS + plans_height(st, ctx.monitor) - 10.0 }).min(max).min(620.0)),
            Island::Github => (400.0, 260.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Battery => {
                let n = hub_list(st, ctx.monitor).len();
                let h = if st.hub.is_none() {
                    254.0
                } else if n == 0 {
                    230.0
                } else {
                    PAD * 2.0 + 34.0 + n as f32 * 68.0 + 4.0
                };
                (404.0, h.min(max).min(620.0))
            }
            Island::DynamicLock => (404.0, 288.0f32.min(max)),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            Island::Tray => {
                let bar = st.displays.iter().find(|d| d.id == ctx.monitor).map_or(&st.cfg.bar, |d| st.cfg.bar_for(&d.key));
                let n = unpinned_tray(st, bar).len();
                if n == 0 {
                    (300.0, 150.0)
                } else {
                    let cols = n.min(6);
                    (PAD * 2.0 + cols as f32 * 44.0, PAD * 2.0 + 30.0 + n.div_ceil(cols) as f32 * 42.0 + 4.0)
                }
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let monitor = ui.ctx.monitor;
            let view = &st.memory_at(monitor).panel;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            let mut h = a.cut_top(24.0);
            a.cut_top(6.0);
            ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Memory)));
            h.cut_right(6.0);
            let summary = match (view.used.number(), view.total.number()) {
                (true, true) => format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)),
                (true, false) => bytes(s.mem_used),
                (false, true) => bytes(s.mem_total),
                _ => String::new(),
            };
            if !summary.is_empty() {
                let w = ui.p.measure(&summary, 12.5, 400) + 4.0;
                ui.right(&summary, h.cut_right(w), 12.5, 400, c.dim);
            }
            ui.text(tr("Memory"), h, 15.0, 600, c.text);
            let mut hist: Vec<f32> = st.mem_usage.iter().copied().collect();
            while hist.len() < 60 {
                hist.insert(0, 0.0);
            }
            let chart = view.percent.chart().then_some(&hist[hist.len() - 60..]);
            memory_card(ui, &mut a, v, chart, view.percent.number(), view.percent != MeterShow::Off);
            if view.used.chart() {
                memory_chart_card(ui, &mut a, tr("Used memory"), &hist[hist.len() - 60..], load_color(&c, v));
            }
            if view.total.chart() {
                let flat = vec![1.0f32; 60];
                memory_chart_card(ui, &mut a, tr("Total memory"), &flat, c.faint);
            }
            if view.processes {
                top(ui, a, true);
            }
        }
        Island::Cpu => {
            let monitor = ui.ctx.monitor;
            let view = &st.cpu_at(monitor).panel;
            let mut h = a.cut_top(24.0);
            a.cut_top(6.0);
            ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Cpu)));
            ui.text(tr("Processor"), h, 15.0, 600, c.text);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            if view.usage != MeterShow::Off {
                let chart = view.usage.chart().then_some((&h[h.len() - 60..], load_color(&c, st.stats.cpu)));
                metric_card(ui, &mut a, &percent(st.stats.cpu), tr("in use"), c.text, view.usage.number(), chart);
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
                    let h = series(&st.cpu_temp, 100.0, t / 100.0);
                    let chart = view.temp.chart().then_some((h.as_slice(), if t >= 70.0 { col } else { c.accent }));
                    metric_card(ui, &mut a, &format!("{t:.0}°C"), tr("Temperature"), col, view.temp.number(), chart);
                }
            }
            if view.power != MeterShow::Off {
                if let Some(w) = st.stats.power {
                    let peak = st.cpu_power.iter().copied().fold(100.0f32, f32::max) * 1.1;
                    let h = series(&st.cpu_power, peak, w / peak);
                    let chart = view.power.chart().then_some((h.as_slice(), c.accent));
                    metric_card(ui, &mut a, &format!("{w:.0} W"), tr("Power draw"), c.text, view.power.number(), chart);
                }
            }
            top(ui, a, false);
        }
        Island::Gpu => {
            let mut h = a.cut_top(24.0);
            a.cut_top(6.0);
            ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Gpu)));
            ui.text(tr("Graphics"), h, 15.0, 600, c.text);
            let view = &st.gpu_at(ui.ctx.monitor).panel;
            if st.stats.gpus.is_empty() {
                let e = a.center(a.w - 40.0, 78.0);
                gpu_icon(ui.p, rect(e.x, e.y, e.w, 26.0), c.faint);
                ui.center(tr("No GPU found"), rect(e.x, e.y + 32.0, e.w, 20.0), 13.0, 600, c.dim);
                ui.center(tr("An NVIDIA GPU with NVML is needed"), rect(e.x, e.y + 52.0, e.w, 18.0), 12.0, 400, c.faint);
            } else {
                let card_h = gpu_card_height(view);
                for (i, gpu) in st.stats.gpus.iter().enumerate() {
                    if i > 0 {
                        a.cut_top(10.0);
                    }
                    let r = a.cut_top(card_h);
                    gpu_card(ui, r, gpu, i, view);
                }
            }
        }
        Island::Network => {
            let monitor = ui.ctx.monitor;
            let view = &st.network_at(monitor).panel;
            let mut h = a.cut_top(24.0);
            a.cut_top(6.0);
            ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Network)));
            h.cut_right(6.0);
            let name = if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name };
            let w = ui.p.measure(name, 12.5, 400) + 4.0;
            ui.right(name, h.cut_right(w), 12.5, 400, c.dim);
            ui.text(tr("Network"), h, 15.0, 600, c.text);
            if view.down.chart() || view.up.chart() {
                let r = a.cut_top(138.0);
                a.cut_top(12.0);
                ui.card(r);
                let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
                let series = |down: bool| -> Vec<f32> {
                    let mut h: Vec<f32> = st.traffic.iter().map(|t| if down { t.0 } else { t.1 } / peak).collect();
                    while h.len() < 60 {
                        h.insert(0, 0.0);
                    }
                    h
                };
                if view.down.chart() {
                    ui.p.chart(r.inset(12.0, 16.0), &series(true), 2.0, c.accent, true);
                }
                if view.up.chart() {
                    ui.p.chart(r.inset(12.0, 16.0), &series(false), 2.0, c.good, !view.down.chart());
                }
                ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            }
            let mut cards: Vec<(&str, f64, smooth_core::color::Color)> = vec![];
            if view.down.number() {
                cards.push((tr("Download"), st.stats.down, c.accent));
            }
            if view.up.number() {
                cards.push((tr("Upload"), st.stats.up, c.good));
            }
            if !cards.is_empty() {
                for (r, (l, v, col)) in a.columns(cards.len(), 10.0).into_iter().zip(cards) {
                    ui.card(r);
                    ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                    ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                    ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
                }
            }
        }
        Island::Disk => {
            let monitor = ui.ctx.monitor;
            let view = &st.disk_at(monitor).panel;
            let mut h = a.cut_top(24.0);
            a.cut_top(6.0);
            ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Disk)));
            ui.text(tr("Disks"), h, 15.0, 600, c.text);
            a.cut_top(4.0);
            let card_h = disk_card_height(view);
            let charts = view.free.chart() || view.active.chart();
            for (index, d) in st.stats.disks.iter().enumerate() {
                let r = a.cut_top(card_h).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                let mut parts: Vec<String> = vec![];
                if view.active.number() {
                    parts.push(format!("{} {}", percent(d.busy), tr("active")));
                }
                if view.free.number() {
                    parts.push(format!("{} {}", bytes(d.free), tr("free")));
                }
                if !parts.is_empty() {
                    let summary = parts.join(" · ");
                    let w = (ui.p.measure(&summary, 12.0, 400) + 4.0).min(220.0);
                    ui.right(&summary, t.cut_right(w), 12.0, 400, c.dim);
                }
                ui.text(&name, t, 13.0, 600, c.text);
                if charts {
                    let ch = rect(q.x, q.y + 4.0, q.w, 20.0);
                    if view.free.chart() {
                        let hfree = fractions(st.disk_free.get(index), if d.total > 0 { d.free as f32 / d.total as f32 } else { 0.0 });
                        ui.p.chart(ch, &hfree, 1.6, c.good, true);
                    }
                    if view.active.chart() {
                        let hbusy = fractions(st.disk_busy.get(index), d.busy);
                        ui.p.chart(ch, &hbusy, 1.6, load_color(&c, d.busy), !view.free.chart());
                    }
                }
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.p.fill(b, 3.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Battery => battery(ui, a),
        Island::DynamicLock => dynamic_lock(ui, a),
        Island::Tray => {
            let bar = st.displays.iter().find(|d| d.id == ui.ctx.monitor).map_or(&st.cfg.bar, |d| st.cfg.bar_for(&d.key));
            let icons = unpinned_tray(st, bar);
            let mut h = a.cut_top(24.0);
            a.cut_top(6.0);
            ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Tray)));
            ui.text(tr("System tray"), h, 15.0, 600, c.text);
            if icons.is_empty() {
                ui.empty(a, g::APPS, tr("No icons in the background"), "");
                return;
            }
            let cols = icons.len().min(6);
            let dragging = st.dragging.clone();
            for row in icons.chunks(cols) {
                for (i, r) in row.iter().zip(a.cut_top(42.0).columns(cols, 0.0)) {
                    let t = &st.tray[*i];
                    let key = st.tray_keys.get(*i).filter(|k| !k.is_empty()).cloned();
                    let q = r.center(38.0, 38.0);
                    let tip = if t.tip.is_empty() { tr("App in the background").to_string() } else { t.tip.replace(['\r', '\n'], " ") };
                    let s = ui.spot(q, &tip, 11.0, Act::Tray(*i));
                    s.alt = Act::TrayMenu(*i);
                    s.tip = Some(tip);
                    s.drag = key.clone();
                    let pic = format!("tray:{i}");
                    s.pic = Some(pic.clone());
                    if key.as_deref().is_some_and(|k| dragging.as_deref() == Some(k)) {
                        ui.out.sprites.push(Sprite { key: TRAY_PLACEHOLDER.into(), r: q, draw: Drawn::Placeholder, magnify: false });
                        continue;
                    }
                    ui.out.sprites.push(Sprite { key: pic.clone(), r: q.center(20.0, 20.0), draw: tray_drawn(st, &pic), magnify: false });
                }
            }
            if let (Some(key), Some((x, y))) = (dragging.as_deref(), st.drag_at) {
                if let Some(i) = st.tray_keys.iter().position(|k| k == key) {
                    let pic = format!("tray:{i}");
                    ui.out.sprites.push(Sprite { key: TRAY_GHOST.into(), r: rect(x - 14.0, y - 14.0, 28.0, 28.0), draw: tray_drawn(st, &pic), magnify: false });
                }
            }
        }
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let rest = &tasks[ui.ctx.apps.min(tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

fn gpu_card_height(view: &smooth_core::config::GpuView) -> f32 {
    let mut h = 22.0 + 22.0;
    let any = view.memory != MeterShow::Off || view.temp != MeterShow::Off || view.power != MeterShow::Off;
    let charts = (view.memory != MeterShow::Off && view.memory.chart()) || (view.temp != MeterShow::Off && view.temp.chart()) || (view.power != MeterShow::Off && view.power.chart());
    if any {
        h += 4.0 + if charts { 52.0 } else { 30.0 };
    }
    if view.usage.chart() {
        h += 4.0 + 40.0;
    }
    h
}

fn gpu_height(st: &State, monitor: isize) -> f32 {
    let n = st.stats.gpus.len();
    if n == 0 {
        PAD * 2.0 + 30.0 + 80.0
    } else {
        PAD * 2.0 + 30.0 + n as f32 * gpu_card_height(&st.gpu_at(monitor).panel) + (n - 1) as f32 * 10.0
    }
}

fn gpu_card(ui: &mut Ui, r: Rect, gpu: &smooth_platform::stats::Gpu, index: usize, view: &smooth_core::config::GpuView) {
    let (c, st) = (ui.c, ui.st);
    ui.card(r);
    let mut q = r.inset(14.0, 11.0);
    let mut top = q.cut_top(22.0);
    if view.usage.number() {
        let usage = percent(gpu.usage);
        let uw = ui.p.measure(&usage, 16.0, 600) + 4.0;
        ui.right(&usage, top.cut_right(uw), 16.0, 600, load_color(&c, gpu.usage));
    }
    let max_w = (top.w - 8.0).max(0.0);
    let mut name = if gpu.name.is_empty() { "NVIDIA GPU".to_string() } else { gpu.name.clone() };
    if ui.p.measure(&name, 13.5, 600) > max_w {
        let mut out = String::new();
        for ch in name.chars() {
            let mut next = out.clone();
            next.push(ch);
            next.push('…');
            if ui.p.measure(&next, 13.5, 600) > max_w {
                break;
            }
            out.push(ch);
        }
        name = if out.is_empty() { "…".into() } else { out + "…" };
    }
    ui.text(&name, top, 13.5, 600, c.text);
    let mut metrics: Vec<(&'static str, String, MeterShow, Vec<f32>, smooth_core::color::Color)> = Vec::with_capacity(3);
    if view.memory != MeterShow::Off {
        let frac = if gpu.memory_total > 0 { gpu.memory_used as f32 / gpu.memory_total as f32 } else { 0.0 };
        let value = if gpu.memory_total > 0 { vram_text(gpu, view.vram) } else { "—".into() };
        let history = fractions(st.gpu_mem.get(index), frac);
        metrics.push((tr("Memory"), value, view.memory, history, load_color(&c, frac)));
    }
    if view.temp != MeterShow::Off {
        let t = gpu.temp;
        let col = t.map_or(c.dim, |t| {
            if t >= 85.0 {
                c.bad
            } else if t >= 70.0 {
                c.warn
            } else {
                c.text
            }
        });
        let series = series_opt(st.gpu_temp.get(index), 100.0, t.unwrap_or(0.0) / 100.0);
        let chart_col = t.map_or(c.accent, |t| if t >= 70.0 { col } else { c.accent });
        metrics.push((tr("Temperature"), t.map_or("—".into(), |t| format!("{t:.0}°C")), view.temp, series, chart_col));
    }
    if view.power != MeterShow::Off {
        let w = gpu.power;
        let peak = st.gpu_power.get(index).into_iter().flatten().copied().fold(100.0f32, f32::max) * 1.1;
        let series = series_opt(st.gpu_power.get(index), peak, w.unwrap_or(0.0) / peak);
        metrics.push((tr("Power draw"), w.map_or("—".into(), |w| format!("{w:.0} W")), view.power, series, c.accent));
    }
    if !metrics.is_empty() {
        q.cut_top(4.0);
        let charts = metrics.iter().any(|m| m.2.chart());
        let cell_h = if charts { 52.0 } else { 30.0 };
        let cols = q.cut_top(cell_h).columns(metrics.len(), 8.0);
        for (r, (label, value, show, series, col)) in cols.into_iter().zip(metrics) {
            ui.text(label, rect(r.x, r.y, r.w, 12.0), 10.5, 400, c.faint);
            if show.number() {
                ui.text(&value, rect(r.x, r.y + 13.0, r.w, 18.0), 12.0, 600, c.text);
            }
            if show.chart() {
                let cy = if show.number() { r.y + 32.0 } else { r.y + 14.0 };
                let ch = rect(r.x, cy, r.w, (r.y + cell_h - cy).max(8.0));
                ui.p.chart(ch, &series[series.len() - 60..], 1.6, col, true);
            }
        }
    }
    if view.usage.chart() {
        q.cut_top(4.0);
        let h = series_opt(st.gpu_usage.get(index), 1.0, gpu.usage);
        ui.p.chart(q, &h[h.len() - 60..], 1.8, load_color(&c, gpu.usage), true);
    }
}

fn memory_height(st: &State, monitor: isize) -> f32 {
    let view = &st.memory_at(monitor).panel;
    let extra = [view.used, view.total].iter().filter(|m| m.chart()).count() as f32;
    let mut h = PAD * 2.0 + 30.0 + 80.0 + extra * (56.0 + 12.0);
    if view.processes {
        h += 12.0 + 28.0 + 6.0 + TOP as f32 * 38.0;
    }
    h
}

fn cpu_height(st: &State, monitor: isize) -> f32 {
    let view = &st.cpu_at(monitor).panel;
    let cards =
        (view.usage != MeterShow::Off) as u8 as f32 + (view.temp != MeterShow::Off && st.stats.temp.is_some()) as u8 as f32 + (view.power != MeterShow::Off && st.stats.power.is_some()) as u8 as f32;
    PAD * 2.0 + 30.0 + cards * 92.0 + 28.0 + 6.0 + TOP as f32 * 38.0
}

fn network_height(st: &State, monitor: isize) -> f32 {
    let view = &st.network_at(monitor).panel;
    let mut h = PAD * 2.0 + 30.0;
    if view.down.chart() || view.up.chart() {
        h += 150.0;
    }
    if view.down.number() || view.up.number() {
        h += 66.0;
    }
    h
}

fn disk_card_height(view: &smooth_core::config::DiskPanelView) -> f32 {
    if view.free.chart() || view.active.chart() {
        96.0
    } else {
        72.0
    }
}

fn series(history: &std::collections::VecDeque<f32>, scale: f32, fallback: f32) -> Vec<f32> {
    let mut out: Vec<f32> = history.iter().map(|v| (v / scale).clamp(0.0, 1.0)).collect();
    if out.is_empty() {
        out.push(fallback.clamp(0.0, 1.0));
    }
    while out.len() < 60 {
        out.insert(0, out[0]);
    }
    out.truncate(60);
    out
}

fn series_opt(history: Option<&std::collections::VecDeque<f32>>, scale: f32, fallback: f32) -> Vec<f32> {
    let mut out: Vec<f32> = history.map(|h| h.iter().map(|v| (v / scale).clamp(0.0, 1.0)).collect()).unwrap_or_default();
    if out.is_empty() {
        out.push(fallback.clamp(0.0, 1.0));
    }
    while out.len() < 60 {
        out.insert(0, out[0]);
    }
    out.truncate(60);
    out
}

fn fractions(history: Option<&std::collections::VecDeque<f32>>, fallback: f32) -> Vec<f32> {
    series_opt(history, 1.0, fallback)
}

fn metric_card(ui: &mut Ui, a: &mut Rect, value: &str, label: &str, color: smooth_core::color::Color, number: bool, chart: Option<(&[f32], smooth_core::color::Color)>) {
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(14.0, 12.0);
    if number {
        let left = q.cut_left(104.0);
        ui.text(value, rect(left.x, left.y + 4.0, left.w, 32.0), 24.0, 600, color);
        ui.text(label, rect(left.x, left.y + 36.0, left.w, 16.0), 11.0, 400, ui.c.dim);
    } else {
        let top = q.cut_top(16.0);
        ui.text(label, top, 11.0, 400, ui.c.dim);
    }
    if let Some((values, col)) = chart {
        ui.p.chart(q, values, 2.0, col, true);
    }
}

fn memory_card(ui: &mut Ui, a: &mut Rect, v: f32, chart: Option<&[f32]>, show_percent: bool, label: bool) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    if let Some(values) = chart {
        let ch = q.cut_right(112.0);
        ui.p.chart(rect(ch.x, ch.y + 16.0, ch.w, ch.h - 32.0), values, 2.0, load_color(&c, v), true);
    }
    if show_percent {
        ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
        ui.text(tr("in use"), rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
    } else if label {
        ui.text(tr("in use"), rect(q.x, q.cy() - 9.0, q.w, 18.0), 12.5, 400, c.dim);
    }
}

fn memory_chart_card(ui: &mut Ui, a: &mut Rect, label: &str, values: &[f32], col: smooth_core::color::Color) {
    let r = a.cut_top(56.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(14.0, 8.0);
    let t = q.cut_top(14.0);
    ui.text(label, t, 11.0, 400, ui.c.dim);
    ui.p.chart(q, values, 1.8, col, true);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}%") } else { format!("{p:.0}%") };
    if smooth_core::i18n::polish() {
        s.replace('.', ",")
    } else {
        s
    }
}
fn tray_drawn(st: &State, key: &str) -> Drawn {
    match st.icon(key) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Letter(String::new()),
    }
}

fn top(ui: &mut Ui, mut a: Rect, memory: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.text(if memory { tr("Takes the most memory") } else { tr("Works the hardest") }, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&if memory { bytes(p.memory) } else { share(p.cpu) }, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monitor = ui.ctx.monitor;
    let gear = rect(a.right() - 28.0, a.y - 2.0, 30.0, 30.0);
    let Some(w) = st.weather_at(monitor) else {
        ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Weather)));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Weather)));
        return;
    };
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Weather)));
    let town = st.weather_cfg_at(monitor).town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    h.cut_right(34.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, monitor, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Feels like"), degrees(st, monitor, w.feels)), (tr("Wind"), format!("{:.0} km/h", w.wind)), (tr("Humidity"), format!("{:.0}%", w.humidity))]) {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, monitor, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { format!("{rain:.0}%") } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, monitor, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, monitor, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        _ if w.length == 5 * 3600 => tr("5 hours"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// What a limit is called where room is short: `5H`, `Week`, `Month`.
pub fn window_tag(w: &Window) -> String {
    if w.label.is_empty() && w.length == 5 * 3600 {
        return "5H".into();
    }
    window_name(w)
}
/// The accounts of the panel for one screen.
fn plans(st: &State, monitor: isize) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(st.ai_at(monitor), &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {} {}", window_name(w), tr("at this pace runs out in"), span(s)))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 10.0
}
fn plans_height(st: &State, monitor: isize) -> f32 {
    plans(st, monitor).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let monitor = ui.ctx.monitor;
    let ai = st.ai_at(monitor);
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st, monitor).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    let row = a.cut_top(30.0).inset(0.0, 1.0);
    let key = st.display_key(monitor).to_string();
    let items = [("The most used", Number::Fullest), ("5 hours", Number::Session), ("Week", Number::Week), ("Month", Number::Month)].map(|(name, n)| {
        let k = key.clone();
        (tr(name).to_string(), ai.numbers.contains(&n), Act::Set(Rc::new(move |c: &mut smooth_core::config::Config| c.ai_for_mut(&k).flip(n))))
    });
    checks(ui, row, &items);
    a.cut_top(8.0);
    ui.out.body = Some((a, plans_height(st, monitor)));
}
/// Side-by-side boxes that can each be ticked on their own.
fn checks(ui: &mut Ui, r: Rect, items: &[(String, bool, Act)]) {
    let c = ui.c;
    let gap = 5.0;
    let widths: Vec<f32> = items.iter().map(|(label, ..)| ui.p.measure(label, 12.0, 500) + 32.0).collect();
    let total = widths.iter().sum::<f32>() + gap * items.len().saturating_sub(1) as f32;
    let fit = if total > r.w { r.w / total } else { 1.0 };
    let mut x = r.x;
    for ((label, on, act), w) in items.iter().zip(widths) {
        let w = w * fit;
        let cell = rect(x, r.y, w, r.h);
        ui.p.fill(cell, 9.5, if *on { c.raised } else { c.well });
        let box_r = rect(cell.x + 8.0, cell.cy() - 6.0, 12.0, 12.0);
        ui.p.fill(box_r, 3.0, if *on { c.accent } else { c.track });
        if *on {
            ui.p.icon(g::CHECK, box_r, 9.0, c.on_accent);
        }
        ui.text(label, rect(box_r.right() + 5.0, cell.y, cell.right() - box_r.right() - 12.0, cell.h), 12.0, 500, if *on { c.text } else { c.dim });
        let s = ui.spot(cell, label, 9.5, act.clone());
        s.role = Role::Toggle(*on);
        x += w + gap * fit;
    }
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = format!("{} {}", tr("Last seen"), span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.ai_at(ui.ctx.monitor).shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => format!("{} {}", tr("resets in"), span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, load_color(&c, v));
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.ai_at(ui.ctx.monitor).shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(
            &plural(p.spare as u64, "reset left to use", "resets left to use", ["reset do wykorzystania", "resety do wykorzystania", "resetów do wykorzystania"], "次重設可用"),
            q.cut_top(LINE),
            12.0,
            400,
            c.dim,
        );
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monitor = ui.ctx.monitor;
    let user = &st.feeds_at(monitor).github;
    let github = st.github_at(monitor);
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Github)));
    h.cut_right(4.0);
    let w = ui.p.measure(user, 12.5, 400) + 4.0;
    ui.right(user, h.cut_right(w), 12.5, 400, c.dim);
    ui.text("GitHub", h, 15.0, 600, c.text);
    if user.is_empty() || github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Github)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(github, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(github: &[(Date, u8, u32)], today: Date) -> u64 {
    let n = |d: Date| github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// The devices Battery Hub knows, not hidden in the screen's settings.
fn hub_list(st: &State, monitor: isize) -> Vec<&HubDevice> {
    st.hub.as_ref().map(|s| s.ordered(&st.battery_at(monitor).hidden)).unwrap_or_default()
}

/// Where Battery Hub's executable is: the screen's settings, else the path Battery Hub saves for itself.
pub fn hub_exe(st: &State, monitor: isize) -> Option<String> {
    let own = st.battery_at(monitor).exe.trim();
    if !own.is_empty() {
        return Some(own.to_string());
    }
    let saved = smooth_platform::util::reg_text(windows::Win32::System::Registry::HKEY_CURRENT_USER, r"SOFTWARE\BatteryHub", "ExePath").unwrap_or_default();
    let saved = saved.trim();
    (saved.ends_with(".exe") && std::path::Path::new(saved).is_file()).then(|| saved.to_string())
}

fn kind_glyph(kind: &str) -> char {
    match kind {
        "headset" | "headphones" => g::HEADPHONES,
        "keyboard" => g::KEYBOARD,
        "mouse" => g::MOUSE,
        "gamepad" | "controller" => g::GAMEPAD,
        _ => g::BATTERY[10],
    }
}

/// The name a device shows: the custom one from the settings, else the one Battery Hub reports.
/// A custom name made only of spaces hides the name for that device.
pub fn hub_name<'a>(st: &'a State, monitor: isize, d: &'a HubDevice) -> &'a str {
    match st.battery_at(monitor).names.get(&d.id) {
        Some(s) if !s.is_empty() && s.trim().is_empty() => "",
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => d.name.as_str(),
    }
}

/// The built-in icon of a device: the chosen kind, or the one its kind calls for.
pub fn hub_icon_glyph(kind: &str, choice: Option<&str>) -> char {
    match choice {
        Some("mouse") => g::MOUSE,
        Some("keyboard") => g::KEYBOARD,
        Some("headset") => g::HEADPHONES,
        Some("gamepad") => g::GAMEPAD,
        Some("speaker") => g::SPEAKER,
        _ => kind_glyph(kind),
    }
}

fn connection_name(c: &str) -> &'static str {
    match c {
        "wired" => tr("Wired"),
        "wireless24" => "2.4G",
        "bluetooth" => "Bluetooth",
        _ => "",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockView {
    Disabled,
    NoDevice,
    RadioOff,
    Error,
    Paused,
    Searching,
    Present,
    Lost,
}

/// What the dynamic lock is doing, combining the phone radio, settings and session state.
pub fn lock_view(st: &State, now: Instant) -> LockView {
    if !st.cfg.lock.enabled {
        return LockView::Disabled;
    }
    if st.cfg.lock.device.is_empty() {
        return LockView::NoDevice;
    }
    match &st.phone.state {
        os::phone::State::NoDevice => LockView::NoDevice,
        os::phone::State::RadioOff => LockView::RadioOff,
        os::phone::State::Unavailable(_) => LockView::Error,
        os::phone::State::Present | os::phone::State::Absent => match st.lock.phase(now) {
            LockPhase::Disabled => LockView::Disabled,
            LockPhase::Paused => LockView::Paused,
            LockPhase::Searching => LockView::Searching,
            LockPhase::Present => LockView::Present,
            LockPhase::Lost => LockView::Lost,
        },
    }
}

/// Whether the phone radio last saw the phone; `None` when it could not tell.
pub fn lock_signal(st: &State) -> Option<bool> {
    match &st.phone.state {
        os::phone::State::Present => Some(true),
        os::phone::State::Absent => Some(false),
        _ => None,
    }
}

fn dynamic_lock(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let now = Instant::now();
    let view = lock_view(st, now);
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    title(ui, &mut a, tr("Dynamic lock"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::DynamicLock)));
    a.cut_top(4.0);
    let on = st.cfg.lock.enabled;
    let paused = st.lock.paused_remaining(now).map(|d| d.as_secs() as i64);
    let remaining = st.lock.remaining(now, st.cfg.lock.absent_secs);
    let signal = lock_signal(st);
    let (state_text, state_col) = match view {
        LockView::Disabled => (tr("Off"), c.dim),
        LockView::NoDevice => (tr("Not set"), c.dim),
        LockView::RadioOff => (tr("Bluetooth off"), c.warn),
        LockView::Error => (tr("Unavailable"), c.warn),
        LockView::Paused => (tr("Paused"), c.warn),
        LockView::Searching => (tr("Searching"), c.dim),
        LockView::Present => (tr("Connected"), c.good),
        LockView::Lost => (tr("No signal"), c.warn),
    };
    let name = if st.cfg.lock.name.is_empty() { tr("No phone chosen") } else { st.cfg.lock.name.as_str() };
    let r = a.cut_top(96.0);
    ui.card(r);
    let mut q = r.inset(14.0, 10.0);
    let mut top = q.cut_top(22.0);
    let w = ui.p.measure(state_text, 12.5, 600) + 4.0;
    ui.right(state_text, top.cut_right(w), 12.5, 600, state_col);
    let icon = top.cut_left(22.0);
    ui.p.icon(
        g::PHONE,
        icon,
        16.0,
        match signal {
            Some(true) => c.good,
            Some(false) => c.warn,
            None => c.dim,
        },
    );
    top.cut_left(8.0);
    ui.text(name, top, 13.5, 600, c.text);
    q.cut_top(4.0);
    let detail = match view {
        LockView::Disabled => tr("Dynamic lock is off").to_string(),
        LockView::NoDevice => tr("Choose your phone in settings").to_string(),
        LockView::RadioOff => tr("Bluetooth is off or unavailable").to_string(),
        LockView::Error => tr("Could not check the phone").to_string(),
        LockView::Paused => paused.map_or_else(|| tr("Paused").to_string(), |s| format!("{} {}", tr("Locking resumes in"), smooth_core::date::span(s))),
        LockView::Searching => tr("Waiting to see the phone before arming").to_string(),
        LockView::Present => tr("Phone is nearby").to_string(),
        LockView::Lost => match remaining {
            Some(d) if !d.is_zero() => format!("{} {}", tr("Locking in"), smooth_core::date::span(d.as_secs().max(1) as i64)),
            _ => tr("Waiting for the computer to be idle").to_string(),
        },
    };
    ui.text(&detail, q.cut_top(18.0), 12.0, 400, c.dim);
    let note = match view {
        LockView::Disabled => tr("Double-click the island to turn it on").to_string(),
        LockView::Paused => match signal {
            Some(true) => tr("Phone is nearby").to_string(),
            Some(false) => tr("No signal from the phone").to_string(),
            None => String::new(),
        },
        LockView::Lost | LockView::Present | LockView::Searching => match st.lock.last_seen_age(now) {
            Some(age) => format!("{} {}", tr("Last seen"), smooth_core::date::span(age.as_secs().max(1) as i64)),
            None if signal == Some(false) => tr("No signal from the phone").to_string(),
            None => String::new(),
        },
        LockView::RadioOff | LockView::NoDevice | LockView::Error => match &st.phone.state {
            os::phone::State::Unavailable(e) => e.clone(),
            _ => String::new(),
        },
    };
    if !note.is_empty() {
        ui.text(&note, q.cut_top(18.0), 11.5, 400, c.faint);
    }
    a.cut_top(10.0);
    let r = a.cut_top(44.0);
    ui.card(r);
    ui.p.icon(g::LOCK, rect(r.x + 14.0, r.y, 20.0, r.h), 15.0, if on { c.accent } else { c.dim });
    ui.text(tr("Dynamic lock"), rect(r.x + 42.0, r.y, (r.w - 120.0).max(0.0), r.h), 13.5, 600, c.text);
    ui.toggle(r, 14.0, 16.0, on, tr("Dynamic lock"), Act::LockToggle);
    a.cut_top(10.0);
    let mut h = a.cut_top(18.0);
    if let Some(secs) = paused {
        let text = format!("{} {}", tr("Paused"), smooth_core::date::span(secs));
        let w = ui.p.measure(&text, 12.0, 600) + 4.0;
        ui.right(&text, h.cut_right(w), 12.0, 600, c.warn);
    }
    ui.text(tr("Pause for"), h, 12.0, 400, c.dim);
    a.cut_top(6.0);
    let cells = a.cut_top(34.0).columns(4, 8.0);
    for (cell, (label, mins)) in cells.into_iter().zip([(tr("15 min"), 15u32), (tr("1 hour"), 60), (tr("4 hours"), 240), (tr("Resume"), 0)]) {
        if mins == 0 {
            let kind = if paused.is_some() { Kind::Primary } else { Kind::Quiet };
            ui.button(cell, None, label, kind, Act::LockPause(None));
        } else {
            ui.button(cell, None, label, Kind::Normal, Act::LockPause(Some(mins)));
        }
    }
}

fn battery(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monitor = ui.ctx.monitor;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let refresh = rect(a.right() - 58.0, a.y - 3.0, 30.0, 30.0);
    title(ui, &mut a, tr("Device battery"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Battery)));
    ui.icon_button(refresh, g::REFRESH, tr("Refresh"), Act::BatteryRefresh);
    a.cut_top(4.0);
    let Some(snap) = &st.hub else {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BATTERY[10], tr("Battery Hub is not running"), tr("Open Battery Hub to see device levels"));
        match hub_exe(st, monitor) {
            Some(exe) => {
                ui.button(foot, None, tr("Open Battery Hub"), Kind::Primary, Act::Url(exe));
            }
            None => {
                ui.center(tr("Set the path to Battery Hub in settings"), foot, 12.0, 400, c.faint);
            }
        }
        return;
    };
    let list = snap.ordered(&st.battery_at(monitor).hidden);
    if list.is_empty() {
        ui.empty(a, g::BATTERY[10], tr("No devices"), tr("Add your devices in Battery Hub"));
        return;
    }
    let n = list.len() as u64;
    let sub = plural(n, "device", "devices", ["urządzenie", "urządzenia", "urządzeń"], "台裝置");
    let w = ui.p.measure(&sub, 12.5, 400) + 4.0;
    let mut h = rect(a.x, a.y - 30.0, a.w - 66.0, 24.0);
    ui.right(&sub, h.cut_right(w), 12.5, 400, c.dim);
    ui.out.body = Some((a, list.len() as f32 * 68.0 + 2.0));
}

fn hub_row(ui: &mut Ui, r: Rect, d: &HubDevice) {
    let (st, c) = (ui.st, ui.c);
    let monitor = ui.ctx.monitor;
    ui.card(r);
    let mut q = r.inset(14.0, 9.0);
    let level = d.reading();
    let mut top = q.cut_top(20.0);
    let state_text = match level {
        Some(l) => format!("{l}%"),
        None if !d.online => tr("Offline").to_string(),
        None => tr("Unknown").to_string(),
    };
    let col = if d.low() {
        c.bad
    } else if !d.online || level.is_none() {
        c.faint
    } else if d.charging {
        c.good
    } else {
        c.text
    };
    let w = ui.p.measure(&state_text, 13.5, 600) + 4.0;
    ui.right(&state_text, top.cut_right(w), 13.5, 600, col);
    let icon = top.cut_left(22.0);
    let choice = st.battery_at(monitor).icons.get(&d.id).map(|s| s.as_str()).filter(|s| !s.is_empty());
    match choice.filter(|s| s.contains(":\\")) {
        Some(path) => ui.picture(&IconRef::File(path.to_string()), icon),
        None => {
            ui.p.icon(hub_icon_glyph(&d.kind, choice), icon, 16.0, if d.online { c.dim } else { c.faint });
        }
    }
    top.cut_left(8.0);
    let name = hub_name(st, monitor, d);
    if !name.is_empty() {
        ui.text(name, top, 13.5, 600, if d.online { c.text } else { c.dim });
    }
    let line = q.cut_top(14.0);
    let mut parts: Vec<String> = Vec::new();
    let conn = connection_name(&d.connection);
    if !conn.is_empty() {
        parts.push(conn.to_string());
    }
    if !d.config.is_empty() {
        parts.push(d.config.clone());
    }
    if d.charging {
        parts.push(tr("Charging").to_string());
    }
    if d.online && d.updated_at > 0 {
        parts.push(format!("{} {}", tr("Updated"), st.clock(minutes(d.updated_at / 1000))));
    }
    ui.text(&parts.join(" · "), line, 11.5, 400, c.dim);
    q.cut_top(2.0);
    let bar = q.cut_top(6.0);
    ui.p.fill(bar, 3.0, c.track);
    if let Some(l) = level {
        let v = l.min(100) as f32 / 100.0;
        let col = if d.low() {
            c.bad
        } else if d.charging {
            c.good
        } else {
            c.accent
        };
        if v > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(6.0), 6.0), 3.0, col);
        }
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, monitor: isize, id: &str) -> Option<&'a Player> {
    if !st.home_at(monitor).media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, ui.ctx.monitor, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    if !w.minimized {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st, ui.ctx.monitor).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        return;
    }
    if *w == What::Widget(Island::Battery) {
        let list = hub_list(st, ui.ctx.monitor);
        for d in list {
            a.cut_top(8.0);
            let r = a.cut_top(60.0);
            hub_row(ui, r, d);
        }
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, chinese: false, accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn battery_name_can_be_hidden_with_a_space() {
        let mut st = example();
        let d = HubDevice {
            id: "d".into(),
            name: "Mouse".into(),
            level: Some(50),
            charging: false,
            online: true,
            kind: "mouse".into(),
            source: String::new(),
            connection: String::new(),
            approx: String::new(),
            updated_at: 0,
            low_battery: -1,
            config: String::new(),
        };
        assert_eq!(hub_name(&st, 1, &d), "Mouse");
        st.cfg.battery.names.insert("d".into(), " ".into());
        assert_eq!(hub_name(&st, 1, &d), "");
        st.cfg.battery.names.insert("d".into(), " My mouse ".into());
        assert_eq!(hub_name(&st, 1, &d), "My mouse");
        st.cfg.battery.names.insert("d".into(), String::new());
        assert_eq!(hub_name(&st, 1, &d), "Mouse");
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, 1, "Player").is_none());
        assert!(preview_player(&st, 1, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, 1, "Player").is_none());
        assert_eq!(preview_player(&st, 1, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, 1, "Player").unwrap().key, 2);
        assert!(preview_player(&st, 1, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, 1, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, 1, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, 1, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, 1, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, 1, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, 1, "Player").is_some());
    }

    #[test]
    fn a_single_window_still_gets_a_preview_panel() {
        let st = example();
        let ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        assert!(!st.windows_on("Player", 1).is_empty());
        let (w, h) = size(&st, ctx, &what);
        assert_eq!(w, 256.0);
        assert!((196.0..=196.0 + TRANSPORT).contains(&h));
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }
}
