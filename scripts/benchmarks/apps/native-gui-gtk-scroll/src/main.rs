//! Scrolling cost of the GTK backend's renderers (Linux only).
//!
//! Opens one 1600x1000 window, then scrolls it by a fixed step on every frame
//! for a fixed number of frames, driven by GTK's own frame clock, and reports:
//!
//! - the paint phase of each frame (frame clock `before-paint` to
//!   `after-paint`: tick callbacks, layout, snapshot and render),
//! - the interval between frames (60 Hz is 16.7 ms),
//! - process CPU time per frame (all threads, including GPU driver threads).
//!
//! Scenarios: `grid` (a `DataGrid` with 20,000 rows x 8 columns, set `ROWS`
//! to change it; the widget's own cairo painter) and `widgets` (a scrolling container with 400
//! rows of label, button, check box and text input).
//!
//! The renderer comes from the backend's normal startup settings, so compare
//! `NATIVE_GUI_GTK_RENDERER=gpu` with `NATIVE_GUI_GTK_RENDERER=software`.
//! Prints one JSON line.
//!
//!     cargo run --release -- grid
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gtk::prelude::*;
use gtk4 as gtk;
use native_gui::backend::linux_gtk::{self as ngtk, GtkBackend};
use native_gui::{ContainerDirection, Ui, WidgetKind};

const WARMUP_FRAMES: usize = 30;

fn cpu_ms() -> f64 {
    // SAFETY: getrusage writes into the zeroed struct we pass.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    let tv = |t: libc::timeval| t.tv_sec as f64 * 1000.0 + t.tv_usec as f64 / 1000.0;
    tv(usage.ru_utime) + tv(usage.ru_stime)
}

fn scrollers(widget: &gtk::Widget, out: &mut Vec<gtk::ScrolledWindow>) {
    if let Ok(s) = widget.clone().downcast::<gtk::ScrolledWindow>() {
        out.push(s);
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        scrollers(&c, out);
        child = c.next_sibling();
    }
}

/// The scrolled window with the most content to scroll through.
fn find_scroller(widget: &gtk::Widget) -> Option<gtk::ScrolledWindow> {
    let mut all = Vec::new();
    scrollers(widget, &mut all);
    all.into_iter().max_by(|a, b| {
        let room = |s: &gtk::ScrolledWindow| s.vadjustment().upper() - s.vadjustment().page_size();
        room(a).partial_cmp(&room(b)).unwrap()
    })
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let k = (sorted.len() - 1) as f64 * p;
    let lo = k.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    sorted[lo] + (sorted[hi] - sorted[lo]) * (k - lo as f64)
}

fn main() {
    let scenario = std::env::args().nth(1).unwrap_or_else(|| "grid".into());
    let frames: usize = std::env::var("FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let rows_n: usize = std::env::var("ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let step: f64 = std::env::var("STEP_PX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(48.0);

    ngtk::init().expect("GTK init");
    let renderer = ngtk::requested_renderer();
    let mut ui = Ui::new(GtkBackend::new("dev.native_gui.bench.gtkscroll"));
    let window = ui
        .create(WidgetKind::Window, Some("GTK scroll bench"))
        .unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(window, root).unwrap();
    match scenario.as_str() {
        "grid" => {
            let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
            let rows: Vec<Vec<String>> = (0..rows_n)
                .map(|r| {
                    (0..8)
                        .map(|c| format!("r{r} c{c} {}", (r * 7 + c * 13) % 997))
                        .collect()
                })
                .collect();
            ui.set_data_grid_rows(grid, &rows).unwrap();
            ui.attach(root, grid).unwrap();
            ui.set_flex_grow(grid, 1.0).unwrap();
        }
        "widgets" => {
            let scroll = ui.create(WidgetKind::Container, None).unwrap();
            ui.set_container_direction(scroll, ContainerDirection::Vertical)
                .unwrap();
            ui.set_container_scroll(scroll, false, true).unwrap();
            for i in 0..400 {
                let row = ui.create(WidgetKind::Container, None).unwrap();
                ui.set_container_direction(row, ContainerDirection::Horizontal)
                    .unwrap();
                ui.set_container_gap(row, 8).unwrap();
                let label = ui
                    .create(
                        WidgetKind::Label,
                        Some(&format!("Row {i}: a label with some text")),
                    )
                    .unwrap();
                let button = ui.create(WidgetKind::Button, Some("Button")).unwrap();
                let check = ui.create(WidgetKind::Checkbox, Some("Check")).unwrap();
                let input = ui.create(WidgetKind::TextInput, Some("text")).unwrap();
                for w in [label, button, check, input] {
                    ui.attach(row, w).unwrap();
                }
                ui.attach(scroll, row).unwrap();
            }
            ui.attach(root, scroll).unwrap();
            ui.set_flex_grow(scroll, 1.0).unwrap();
        }
        other => panic!("unknown scenario {other}"),
    }
    ui.set_flex_grow(root, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 1600, 1000).unwrap();
    ui.show(window).unwrap();

    // Let the window map and settle.
    let ctx = gtk::glib::MainContext::default();
    let settle = Instant::now();
    while settle.elapsed().as_millis() < 1500 {
        ctx.iteration(false);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let toplevel = gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|w| w.downcast::<gtk::Window>().ok())
        .find(|w| w.title().is_some_and(|t| t == "GTK scroll bench"))
        .expect("bench window");
    let scroller = find_scroller(toplevel.upcast_ref()).expect("a ScrolledWindow in the window");
    let adj = scroller.vadjustment();
    let clock = toplevel.frame_clock().expect("frame clock");
    let gsk = toplevel
        .renderer()
        .map(|r| r.type_().name().to_string())
        .unwrap_or_default();

    let paint_start = Rc::new(Cell::new(None::<Instant>));
    let paints = Rc::new(RefCell::new(Vec::<f64>::new()));
    let intervals = Rc::new(RefCell::new(Vec::<f64>::new()));
    let last_frame_time = Rc::new(Cell::new(0i64));
    let count = Rc::new(Cell::new(0usize));
    let cpu_at_start = Rc::new(Cell::new(0.0f64));
    let wall_at_start = Rc::new(Cell::new(None::<Instant>));
    let done = Rc::new(Cell::new(false));
    let cpu_total = Rc::new(Cell::new(0.0f64));
    let wall_total = Rc::new(Cell::new(0.0f64));

    {
        let paint_start = paint_start.clone();
        clock.connect_before_paint(move |_| paint_start.set(Some(Instant::now())));
    }
    {
        let (paint_start, paints, count) = (paint_start.clone(), paints.clone(), count.clone());
        clock.connect_after_paint(move |_| {
            if let Some(t) = paint_start.take() {
                if count.get() > WARMUP_FRAMES && count.get() <= WARMUP_FRAMES + frames {
                    paints.borrow_mut().push(t.elapsed().as_secs_f64() * 1000.0);
                }
            }
        });
    }
    {
        let (intervals, last_frame_time, count, done) = (
            intervals.clone(),
            last_frame_time.clone(),
            count.clone(),
            done.clone(),
        );
        let (cpu_at_start, wall_at_start, cpu_total, wall_total) = (
            cpu_at_start.clone(),
            wall_at_start.clone(),
            cpu_total.clone(),
            wall_total.clone(),
        );
        let adj = adj.clone();
        toplevel.add_tick_callback(move |_, clock| {
            let n = count.get() + 1;
            count.set(n);
            let ft = clock.frame_time();
            if n == WARMUP_FRAMES + 1 {
                cpu_at_start.set(cpu_ms());
                wall_at_start.set(Some(Instant::now()));
            } else if n > WARMUP_FRAMES + 1 && n <= WARMUP_FRAMES + frames + 1 {
                intervals
                    .borrow_mut()
                    .push((ft - last_frame_time.get()) as f64 / 1000.0);
            }
            last_frame_time.set(ft);
            if n == WARMUP_FRAMES + frames + 1 {
                cpu_total.set(cpu_ms() - cpu_at_start.get());
                wall_total.set(wall_at_start.get().unwrap().elapsed().as_secs_f64() * 1000.0);
                done.set(true);
                return gtk::glib::ControlFlow::Break;
            }
            // Scroll down by `step`; wrap to the top at the end.
            let mut v = adj.value() + step;
            if v > adj.upper() - adj.page_size() {
                v = 0.0;
            }
            adj.set_value(v);
            gtk::glib::ControlFlow::Continue
        });
    }
    while !done.get() {
        ctx.iteration(true);
    }
    let mut p = paints.borrow().clone();
    p.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut iv = intervals.borrow().clone();
    iv.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let over = |xs: &[f64], ms: f64| xs.iter().filter(|x| **x > ms).count();
    println!(
        "{{\"scenario\":\"{scenario}\",\"renderer\":\"{renderer:?}\",\"gsk\":\"{gsk}\",\"frames\":{frames},\"rows\":{rows_n},\"step_px\":{step},\
\"paint_ms\":{{\"median\":{:.3},\"p90\":{:.3},\"p99\":{:.3},\"max\":{:.3}}},\
\"interval_ms\":{{\"median\":{:.3},\"p90\":{:.3},\"p99\":{:.3},\"over_20ms\":{},\"over_33ms\":{}}},\
\"cpu_ms_per_frame\":{:.3},\"wall_ms\":{:.1},\"fps\":{:.2}}}",
        pct(&p, 0.5), pct(&p, 0.9), pct(&p, 0.99), p.last().copied().unwrap_or(f64::NAN),
        pct(&iv, 0.5), pct(&iv, 0.9), pct(&iv, 0.99), over(&iv, 20.0), over(&iv, 33.4),
        cpu_total.get() / frames as f64, wall_total.get(), frames as f64 * 1000.0 / wall_total.get()
    );
}
