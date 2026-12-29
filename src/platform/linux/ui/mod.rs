#[path = "controls.rs"]
mod controls;
#[path = "dashboard.rs"]
mod dashboard;
#[path = "preferences.rs"]
mod preferences;
#[path = "processes.rs"]
mod processes;
#[path = "tray.rs"]
mod tray;
mod web;
// Bind only the GTK 4, Libadwaita, GLib and Cairo functions used by this window.
// GTK objects stay on the main thread. The worker sends owned snapshots only.
use super::{notifications, Sampler};
use pulse_guard_core::{engine::*, Collector, Mode};
use std::{
    ffi::{c_void, CStr, CString},
    ptr::null_mut as nil,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
type P = *mut c_void;
type Str = *const i8;
extern "C" {
    fn adw_init();
    fn gtk_widget_set_sensitive(w: P, value: i32);
    fn gtk_widget_get_visible(w: P) -> i32;
    fn gtk_widget_set_valign(w: P, v: i32);
    fn gtk_button_set_label(w: P, s: Str);
    fn gtk_editable_set_text(w: P, s: Str);
    fn gtk_image_new_from_icon_name(name: Str) -> P;
    fn gtk_window_new() -> P;
    fn gtk_window_set_title(w: P, s: Str);
    fn gtk_window_set_default_size(w: P, x: i32, y: i32);
    fn gtk_window_set_child(w: P, c: P);
    fn gtk_window_present(w: P);
    fn gtk_widget_unrealize(w: P);
    fn gtk_window_set_focus(w: P, focus: P);
    fn gtk_box_new(vertical: i32, spacing: i32) -> P;
    fn gtk_box_append(w: P, c: P);
    fn gtk_box_remove(w: P, child: P);
    fn gtk_box_set_homogeneous(w: P, on: i32);
    fn gtk_label_new(s: Str) -> P;
    fn gtk_label_set_text(w: P, s: Str);
    fn gtk_label_set_xalign(w: P, x: f32);
    fn gtk_label_set_yalign(w: P, x: f32);
    fn gtk_label_set_ellipsize(w: P, x: i32);
    fn gtk_label_set_wrap(w: P, on: i32);
    fn gtk_label_set_selectable(w: P, on: i32);
    fn gtk_button_new_with_label(s: Str) -> P;
    fn gtk_button_set_child(w: P, c: P);
    fn gtk_widget_add_css_class(w: P, s: Str);
    fn gtk_widget_remove_css_class(w: P, s: Str);
    fn gtk_widget_set_hexpand(w: P, on: i32);
    fn gtk_widget_set_vexpand(w: P, on: i32);
    fn gtk_widget_set_visible(w: P, on: i32);
    fn gtk_widget_set_size_request(w: P, x: i32, y: i32);
    fn gtk_widget_get_width(w: P) -> i32;
    fn gtk_widget_queue_draw(w: P);
    fn gtk_widget_add_controller(w: P, c: P);
    fn gtk_event_controller_get_widget(w: P) -> P;
    fn g_date_time_new_from_unix_local(t: i64) -> P;
    fn g_date_time_format(w: P, s: Str) -> *mut i8;
    fn g_date_time_unref(w: P);
    fn g_free(w: P);
    fn gtk_gesture_click_new() -> P;
    fn gtk_scrolled_window_new() -> P;
    fn gtk_scrolled_window_set_child(w: P, c: P);
    fn gtk_search_entry_new() -> P;
    fn gtk_editable_get_text(w: P) -> Str;
    fn gtk_drawing_area_new() -> P;
    fn gtk_drawing_area_set_draw_func(
        w: P,
        cb: unsafe extern "C" fn(P, P, i32, i32, P),
        data: P,
        free: P,
    );
    fn gtk_css_provider_new() -> P;
    fn gtk_css_provider_load_from_data(w: P, s: Str, len: isize);
    fn gtk_style_context_add_provider_for_display(d: P, w: P, priority: u32);
    fn gdk_display_get_default() -> P;
    fn g_signal_connect_data(w: P, s: Str, cb: P, data: P, free: P, flags: u32) -> usize;
    fn g_timeout_add(ms: u32, cb: unsafe extern "C" fn(P) -> i32, data: P) -> u32;
    fn g_main_loop_new(ctx: P, on: i32) -> P;
    fn g_main_loop_run(l: P);
    fn g_main_loop_quit(l: P);
    fn cairo_set_source_rgba(cr: P, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_line_width(cr: P, w: f64);
    fn cairo_move_to(cr: P, x: f64, y: f64);
    fn cairo_line_to(cr: P, x: f64, y: f64);
    fn cairo_stroke(cr: P);
    fn cairo_arc(cr: P, x: f64, y: f64, r: f64, a: f64, b: f64);
    fn cairo_fill(cr: P);
    fn cairo_close_path(cr: P);
    fn cairo_set_font_size(cr: P, size: f64);
    fn cairo_show_text(cr: P, s: Str);
    fn cairo_rectangle(cr: P, x: f64, y: f64, w: f64, h: f64);
    fn adw_style_manager_get_default() -> P;
    fn adw_style_manager_set_color_scheme(w: P, mode: i32);
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', " ")).unwrap()
}
unsafe fn class(w: P, s: &str) {
    gtk_widget_add_css_class(w, c(s).as_ptr())
}
unsafe fn label(b: P, s: &str, css: &str) -> P {
    let l = gtk_label_new(c(s).as_ptr());
    gtk_label_set_xalign(l, 0.);
    class(l, css);
    gtk_box_append(b, l);
    l
}
unsafe fn set(l: P, s: &str) {
    gtk_label_set_text(l, c(s).as_ptr())
}
unsafe fn row(b: P, vert: i32, gap: i32) -> P {
    let w = gtk_box_new(vert, gap);
    gtk_box_append(b, w);
    w
}
unsafe fn button(b: P, s: &str) -> P {
    let w = gtk_button_new_with_label(c(s).as_ptr());
    gtk_box_append(b, w);
    w
}
unsafe fn connect(w: P, s: &str, cb: P, d: P) {
    g_signal_connect_data(w, c(s).as_ptr(), cb, d, nil(), 0);
}
const TITLES: [&str; 5] = ["CPU", "Memory", "Storage", "Network", "GPU"];
const COLORS: [(f64, f64, f64); 5] = [
    (0.24, 0.85, 0.75),
    (0.70, 0.57, 1.),
    (1., 0.70, 0.32),
    (0.32, 0.71, 1.),
    (1., 0.49, 0.65),
];
const METRICS: [[&str; 2]; 5] = [
    ["Utilization", "Logical processors"],
    ["Memory in use", "Swap in use"],
    ["Read speed", "Write speed"],
    ["Receive", "Send"],
    ["GPU utilization", "Dedicated GPU memory"],
];
const KEYS: [[&str; 4]; 5] = [
    [
        "Average clock",
        "Logical CPUs",
        "Processes",
        "CPU temperature",
    ],
    ["Usable RAM", "Available", "Cached", "Swap capacity"],
    [
        "Root used",
        "Root available",
        "NVMe temperature",
        "Physical drives",
    ],
    [
        "Received total",
        "Sent total",
        "Physical interfaces",
        "Virtual excluded",
    ],
    ["Temperature", "Power draw", "VRAM capacity", "VRAM free"],
];
struct Ui {
    web: P,
    shell: P,
    side: P,
    native: P,
    back: P,
    win: P,
    main_loop: P,
    startup: P,
    quit: P,

    history: History,
    chosen: Option<Instant>,
    metric: usize,
    sort: usize,
    view: usize,
    performance: P,
    table: P,
    proc: processes::Processes,
    hardware: P,
    title: P,
    model: P,
    graphs: [P; 2],
    labels: [P; 2],
    readings: [P; 2],
    ceilings: [P; 2],
    keys: [P; 4],
    stats: [P; 4],
    minis: [P; 5],
    cards: [P; 5],
    numbers: [P; 5],
    sorts: [P; 3],
    status: P,

    live: P,

    axis: P,
    tools: P,
    search: P,
    body: P,
    tabs: [P; 7],
    preferences: preferences::Preferences,
    controls: controls::Controls,
    dash: dashboard::Dashboard,
    heading: P,
    pages: [P; 2],
    page: usize,
}
fn value(i: usize, j: usize, v: Value) -> String {
    match (i, j) {
        (0, _) | (4, 0) => pct(v),
        (1, _) | (4, 1) => size(v),
        _ => rate(v),
    }
}
fn span(h: &History) -> f64 {
    match (h.0.front(), h.0.back()) {
        (Some(a), Some(b)) => (b.at - a.at).as_secs_f64().max(5.),
        _ => 5.,
    }
}
fn scale(h: &History, i: usize, j: usize) -> f64 {
    match (i, j) {
        (0, _) | (4, 0) => 100.,
        (4, 1) => {
            h.0.back()
                .and_then(|f| f.limits[2])
                .unwrap_or_else(|| h.0.iter().filter_map(|f| f.charts[4][1]).fold(1., f64::max))
                .max(1.)
        }
        (1, _) => h.0.back().and_then(|f| f.limits[j]).unwrap_or(1.).max(1.),
        _ => h.0.iter().filter_map(|f| f.charts[i][j]).fold(1., f64::max),
    }
}
fn stamp(f: &Frame) -> String {
    let t = f
        .wall
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    unsafe {
        let d = g_date_time_new_from_unix_local(t as i64);
        if d.is_null() {
            return String::new();
        }
        let raw = g_date_time_format(d, c("%H:%M:%S").as_ptr());
        g_date_time_unref(d);
        if raw.is_null() {
            return String::new();
        }
        let out = CStr::from_ptr(raw).to_string_lossy().into_owned();
        g_free(raw.cast());
        out
    }
}
unsafe fn active(w: P, on: bool) {
    if on {
        class(w, "selected")
    } else {
        gtk_widget_remove_css_class(w, c("selected").as_ptr())
    }
}
impl Ui {
    unsafe fn render(&mut self) {
        if HIDDEN.load(Ordering::Relaxed) {
            return;
        }
        let Some(last) = self.history.0.back() else {
            return;
        };
        let home = self.view == web::HOME;
        if !self.web.is_null() {
            gtk_widget_set_visible(self.web, home as i32);
        }
        gtk_widget_set_visible(self.native, (!home) as i32);
        if home {
            web::push(self, last);
            return;
        }
        let f = self
            .history
            .0
            .iter()
            .find(|f| Some(f.at) == self.chosen)
            .unwrap_or(last);
        let past = f.at != last.at;
        if !past {
            self.chosen = None;
        }
        let history_tools = self.web.is_null() || self.view == 0 || past;
        gtk_widget_set_visible(self.side, history_tools as i32);
        for tab in &self.tabs[..5] {
            gtk_widget_set_visible(*tab, history_tools as i32);
        }
        for i in 0..5 {
            let v = match i {
                0 | 1 | 4 => pct(if i == 4 { f.charts[4][0] } else { f.values[i] }),
                _ => rate(f.values[i]),
            };
            set(self.numbers[i], &v);
            active(self.cards[i], self.metric == i && self.view == 0);
            gtk_widget_queue_draw(self.minis[i]);
        }
        for i in 0..3 {
            active(self.sorts[i], self.sort == i);
            active(self.tabs[i], self.view == i)
        }
        gtk_widget_set_visible(self.performance, (self.view == 0) as i32);
        gtk_widget_set_visible(self.preferences.panel, (self.view == 6) as i32);
        for i in 3..self.tabs.len() {
            active(self.tabs[i], self.view == i)
        }
        gtk_widget_set_visible(self.controls.panel, (self.view == 4) as i32);
        let relief = self.view == 5 && std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11");
        let list = self.view == 1 || relief;
        gtk_widget_set_visible(self.controls.windows, (self.view == 5 && !relief) as i32);
        gtk_widget_set_visible(self.proc.relief, relief as i32);
        gtk_widget_set_visible(self.proc.panel, list as i32);
        gtk_widget_set_visible(self.proc.bar, list as i32);
        gtk_widget_set_visible(self.hardware, (self.view == 2) as i32);
        if !list {
            self.proc.clear()
        }
        gtk_button_set_label(
            self.tabs[4],
            c(if self.controls.updates.offer.is_some() {
                "Updates  •"
            } else {
                "Updates"
            })
            .as_ptr(),
        );
        gtk_button_set_label(
            self.tabs[3],
            c(if self.dash.guard.score >= 50 {
                "Guard  •"
            } else {
                "Guard"
            })
            .as_ptr(),
        );
        gtk_widget_set_visible(self.table, (list || self.view == 2) as i32);
        gtk_widget_set_visible(self.dash.panel, (self.view == 3) as i32);
        gtk_widget_set_visible(self.tools, (self.view == 1) as i32);
        gtk_widget_set_visible(self.live, past as i32);
        let state = if past {
            "History"
        } else if last.at.elapsed().as_secs() > 5 {
            "Stale"
        } else {
            "Live"
        };
        set(self.status, &format!("{state}   ·   {}", stamp(f)));
        if self.view == 4 {
            self.controls.render()
        }
        if self.view >= 4 && !relief {
            return;
        }
        if self.view == 3 {
            self.dash.refresh();
            return;
        }
        if self.view == 0 {
            let m = self.metric;
            set(self.title, TITLES[m]);
            set(self.model, &f.titles[m]);
            for j in 0..2 {
                set(self.labels[j], METRICS[m][j]);
                let cores = m == 0 && j == 1;
                set(
                    self.readings[j],
                    &if cores {
                        String::new()
                    } else {
                        value(m, j, f.charts[m][j])
                    },
                );
                set(
                    self.ceilings[j],
                    &if cores {
                        format!("{} shown   ·   0 – 100%", f.cores.len().min(32))
                    } else if f.charts[m][j].is_none() {
                        "No reading".into()
                    } else if m == 1 && f.limits[j] == Some(0.) {
                        "Disabled".into()
                    } else {
                        format!("0 – {}", value(m, j, Some(scale(&self.history, m, j))))
                    },
                );
                gtk_widget_queue_draw(self.graphs[j]);
            }
            for k in 0..4 {
                set(self.keys[k], KEYS[m][k]);
                let v = &f.stats[m][k];
                set(self.stats[k], if v.is_empty() { "—" } else { v });
            }
            set(self.axis,&format!("Last {:.0} seconds     ·     Click a graph to inspect history, then open Processes",span(&self.history)));
            return;
        }
        if self.view == 2 {
            for w in self.pages {
                gtk_widget_set_visible(w, 0);
            }
            set(
                self.heading,
                "Device readings    ·    Graphics, temperatures and root volume refresh every 3 s",
            );
            set(self.body, &f.devices);
            return;
        }
        let q = CStr::from_ptr(gtk_editable_get_text(self.search))
            .to_string_lossy()
            .to_lowercase();
        let mut tasks: Vec<_> = f
            .tasks
            .iter()
            .filter(|p| {
                relief || p.name.to_lowercase().contains(&q) || p.pid.to_string().contains(&q)
            })
            .collect();
        let k = if relief { 1 } else { self.sort };
        tasks.sort_unstable_by(|a, b| {
            b.values[k]
                .partial_cmp(&a.values[k])
                .unwrap()
                .then(a.pid.cmp(&b.pid))
        });
        use processes::COUNT;
        let pages = tasks.len().max(1).div_ceil(COUNT);
        self.page = self.page.min(pages - 1);
        gtk_widget_set_visible(self.pages[0], (self.page > 0) as i32);
        gtk_widget_set_visible(self.pages[1], (self.page + 1 < pages) as i32);
        let start = self.page * COUNT;
        self.proc
            .update(&tasks[start..tasks.len().min(start + COUNT)], last, past);
        set(
            self.heading,
            &format!(
                "{} {}   ·   Page {}/{}   ·   CPU share of machine   ·   Memory is resident size",
                tasks.len(),
                if past {
                    "saved leaders (top 10 per metric)"
                } else {
                    if tasks.len() == 1 {
                        "process"
                    } else {
                        "processes"
                    }
                },
                self.page + 1,
                pages
            ),
        );
    }
}
// Keep tray startup independent of GTK. Transfer the live state into the
// dashboard on first open, preserving alerts, history and trend baselines.
struct Session {
    updates: crate::platform::updates::Updates,
    bus: P,
    main_loop: P,
    ui: P,
    rx: Receiver<Frame>,
    history: History,
    guard: pulse_guard_core::guard::Guard,
}
use std::sync::atomic::{AtomicBool, Ordering};
static HIDDEN: AtomicBool = AtomicBool::new(true);
unsafe extern "C" fn tick(data: P) -> i32 {
    let page = crate::platform::notifications::NOTIFICATION_VIEW.swap(0, Ordering::Relaxed);
    if page != 0 {
        show(data);
        let ui = &mut *((*(data as *const Session)).ui as *mut Ui);
        ui.view = page;
        if page == 5 && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11") {
            ui.controls
                .refresh_windows(ui.history.0.back().map_or(&[][..], |f| f.tasks.as_slice()));
        }
        ui.render();
    }
    let session = &mut *(data as *mut Session);
    if session.ui.is_null() {
        session.updates.poll();
        while let Ok(f) = session.rx.try_recv() {
            notifications::evaluate(&mut session.guard, &f, &stamp(&f));
            session.history.push(f);
        }
        return 1;
    }
    let u = &mut *(session.ui as *mut Ui);
    let mut changed = u.controls.updates.poll();
    if changed {
        u.controls.render()
    }
    while let Ok(f) = session.rx.try_recv() {
        notifications::evaluate(&mut u.dash.guard, &f, &stamp(&f));
        u.history.push(f);
        changed = true
    }
    if gtk_widget_get_visible(u.win) != 0
        && (changed
            || u.history
                .0
                .back()
                .is_some_and(|f| f.at.elapsed().as_secs() > 5))
    {
        u.render()
    }
    1
}
unsafe extern "C" fn action(w: P, data: P) {
    let u = &mut *(data as *mut Ui);
    let tasks = u.history.0.back().map_or(&[][..], |f| f.tasks.as_slice());
    if w == u.back {
        u.view = web::HOME;
        u.chosen = None;
        u.proc.clear();
        u.render();
        return;
    }
    if u.preferences.clicked(w, &mut u.dash.guard) || u.controls.clicked(w, tasks) {
        return;
    }
    if u.proc.click(
        w,
        u.chosen.is_none()
            && u.history
                .0
                .back()
                .is_some_and(|f| f.at.elapsed().as_secs() <= 5),
    ) {
        u.render();
        return;
    }
    let from_review = w == u.search
        && u.proc
            .reviewing(CStr::from_ptr(gtk_editable_get_text(u.search)).to_bytes());
    if !from_review {
        u.proc.clear();
    }
    if w == u.pages[0] {
        u.page = u.page.saturating_sub(1)
    } else if w == u.pages[1] {
        u.page += 1
    } else {
        u.page = 0
    }
    if w == u.quit {
        g_main_loop_quit(u.main_loop);
        return;
    }
    if w == u.startup {
        startup_label(w, crate::platform::startup::toggle());
        return;
    }
    if w == u.dash.alert {
        u.dash.guard.muted = !u.dash.guard.muted
    }
    if w == u.dash.test {
        u.dash.guard.alert_failed = crate::platform::notifications::notify(
            "Pulse Guard • Test alert",
            "Notifications are working. This is a test only.",
        )
        .is_err();
    }
    if w == u.dash.review {
        let k = u.dash.guard.focus;
        u.chosen = None;
        if u.dash.guard.heat.current.is_some() {
            u.view = 2;
        } else if k == 3 {
            u.view = 0;
            u.metric = 4
        } else {
            u.view = 1;
            u.sort = [1, 0, 2][k];
            gtk_editable_set_text(u.search, c("").as_ptr());
        }
    }
    if w == u.live {
        u.chosen = None
    }
    if let Some(i) = u.cards.iter().position(|x| *x == w) {
        u.metric = i;
        u.view = 0;
        if i < 3 {
            u.sort = i
        }
    }
    if let Some(i) = u.sorts.iter().position(|x| *x == w) {
        u.sort = i
    }
    if let Some(i) = u.tabs.iter().position(|x| *x == w) {
        if i == 5 && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11") {
            u.controls.refresh_windows(tasks)
        }
        if i >= 3 {
            u.chosen = None
        }
        u.view = i
    }
    u.render()
}
unsafe extern "C" fn choose(gesture: P, _: i32, x: f64, _: f64, data: P) {
    let u = &mut *(data as *mut Ui);
    let Some(last) = u.history.0.back() else {
        return;
    };
    let graph = gtk_event_controller_get_widget(gesture);
    let width = gtk_widget_get_width(graph).max(1) as f64;
    let fraction = if graph == u.graphs[1] && u.metric == 0 {
        let count = last.cores.len().min(32);
        let cols = if count > 16 { 8 } else { count.clamp(1, 4) };
        let cell = width / cols as f64;
        ((x % cell) - 3.) / (cell - 12.).max(1.)
    } else {
        (x - 3.) / (width - 6.).max(1.)
    };
    let age = span(&u.history) * (1. - fraction.clamp(0., 1.));
    u.chosen = u
        .history
        .0
        .iter()
        .min_by_key(|f| (((last.at - f.at).as_secs_f64() - age).abs() * 1000.) as u64)
        .map(|f| f.at);
    u.render()
}
unsafe extern "C" fn draw(widget: P, cr: P, width: i32, height: i32, data: P) {
    let u = &*(data as *const Ui);
    let h = &u.history;
    let Some(last) = h.0.back() else { return };
    let mini = u.minis.iter().position(|&p| p == widget);
    let m = mini.unwrap_or(u.metric);
    let j = usize::from(widget == u.graphs[1]);
    let grid = m == 0 && j == 1;
    let count = if grid { last.cores.len().min(32) } else { 1 };
    let cols = if count > 16 { 8 } else { count.min(4) };
    if cols == 0 {
        return;
    }
    let rows = count.div_ceil(cols);
    let (r, g, b) = COLORS[m];
    let max = if mini.is_some() && matches!(m, 2 | 3) {
        h.0.iter().filter_map(|f| f.values[m]).fold(1., f64::max)
    } else {
        scale(h, m, j)
    };
    let seconds = span(h);
    for k in 0..count {
        let cw = width as f64 / cols as f64;
        let ch = height as f64 / rows as f64;
        let left = (k % cols) as f64 * cw + 3.;
        let top = (k / cols) as f64 * ch + 3.;
        let w = cw - if grid { 12. } else { 6. };
        let y = ch - if grid { 10. } else { 6. };
        cairo_set_line_width(cr, 1.);
        cairo_set_source_rgba(cr, r, g, b, 0.14);
        if mini.is_none() {
            cairo_rectangle(cr, left, top, w, y);
        }
        if mini.is_none() && !grid {
            for i in 1..12 {
                let x = left + w * i as f64 / 12.;
                cairo_move_to(cr, x, top);
                cairo_line_to(cr, x, top + y)
            }
            for i in 1..5 {
                let a = top + y * i as f64 / 5.;
                cairo_move_to(cr, left, a);
                cairo_line_to(cr, left + w, a)
            }
        }
        cairo_stroke(cr);
        let mut mark = None;
        let mut points = Vec::new();
        let paint = |points: &mut Vec<(f64, f64)>| {
            if points.is_empty() {
                return;
            }
            let (x0, y0) = points[0];
            cairo_move_to(cr, x0, top + y);
            for &(x, a) in points.iter() {
                cairo_line_to(cr, x, a)
            }
            cairo_line_to(cr, points.last().unwrap().0, top + y);
            cairo_close_path(cr);
            cairo_set_source_rgba(cr, r, g, b, 0.19);
            cairo_fill(cr);
            cairo_set_source_rgba(cr, r, g, b, 1.);
            cairo_set_line_width(cr, if grid || mini.is_some() { 1.35 } else { 2.2 });
            cairo_move_to(cr, x0, y0);
            for &(x, a) in points.iter() {
                cairo_line_to(cr, x, a)
            }
            cairo_stroke(cr);
            points.clear();
        };
        for f in &h.0 {
            let v = if grid {
                f.cores.get(k).copied().flatten()
            } else if mini.is_some() && matches!(m, 2 | 3) {
                f.values[m]
            } else {
                f.charts[m][j]
            };
            if f.gap || v.is_none() {
                paint(&mut points)
            }
            if let Some(n) = v {
                let x = left + w * (1. - (last.at - f.at).as_secs_f64() / seconds);
                let a = top + y * (1. - (n / max).clamp(0., 1.));
                points.push((x, a));
                if f.at == u.chosen.unwrap_or(last.at) {
                    mark = Some((x, a, n))
                }
            }
        }
        paint(&mut points);
        if let Some((x, a, _)) = mark {
            if u.chosen.is_some() {
                cairo_set_line_width(cr, 1.);
                cairo_move_to(cr, x, top);
                cairo_line_to(cr, x, top + y);
                cairo_stroke(cr)
            }
            cairo_arc(
                cr,
                x,
                a,
                if grid || mini.is_some() { 1.6 } else { 3. },
                0.,
                std::f64::consts::TAU,
            );
            cairo_fill(cr)
        }
        if grid {
            cairo_set_source_rgba(cr, 0.85, 0.91, 0.96, 1.);
            cairo_set_font_size(cr, 11.);
            cairo_move_to(cr, left + 5., top + 14.);
            let text = if w > 90. {
                format!("CPU {k}    {}", pct(mark.map(|p| p.2)))
            } else {
                format!("#{k}")
            };
            cairo_show_text(cr, c(&text).as_ptr());
        }
    }
}
unsafe fn startup_label(w: P, state: std::io::Result<bool>) {
    let text = match state {
        Ok(true) => "Start at login   ·   On",
        Ok(false) => "Start at login   ·   Off",
        Err(e) => {
            eprintln!("Startup preference failed: {e}");
            "Startup unavailable"
        }
    };
    active(w, matches!(text, "Start at login   ·   On"));
    gtk_button_set_label(w, c(text).as_ptr());
}
unsafe fn show(data: P) {
    let session = &mut *(data as *mut Session);
    HIDDEN.store(false, Ordering::Relaxed);
    if session.ui.is_null() {
        session.ui = build(session);
    }
    let u = &mut *(session.ui as *mut Ui);
    if u.web.is_null() && web::available() {
        u.web = web::build(u.shell, &u.history);
        web::connect_view(u.web, session.ui);
    }
    u.chosen = None;
    u.view = if u.web.is_null() { 0 } else { web::HOME };
    u.render();
    gtk_window_present(u.win)
}
unsafe extern "C" fn close(win: P, data: P) -> i32 {
    HIDDEN.store(true, Ordering::Relaxed);
    gtk_widget_set_visible(win, 0);
    let u = &mut *(data as *mut Ui);
    if !u.web.is_null() {
        let old = std::mem::replace(&mut u.web, nil());
        gtk_window_set_focus(win, nil());
        web::release(u.shell, old);
    }
    // Keep controls and unsaved edits, but discard the native surface and
    // its backing buffers. Presenting the window realizes it again.
    gtk_widget_unrealize(win);
    #[cfg(target_env = "gnu")]
    g_timeout_add(750, trim_hidden, nil());
    1
}
#[cfg(target_env = "gnu")]
unsafe extern "C" fn trim_hidden(_: P) -> i32 {
    extern "C" {
        fn malloc_trim(pad: usize) -> i32;
    }
    if HIDDEN.load(Ordering::Relaxed) {
        malloc_trim(0);
    }
    0
}
unsafe extern "C" fn brand(_: P, cr: P, _: i32, h: i32, _: P) {
    let y = h as f64 / 2.;
    cairo_set_line_width(cr, 3.2);
    cairo_set_source_rgba(cr, 0.48, 0.94, 0.78, 1.);
    cairo_move_to(cr, 1., y);
    for (x, dy) in [(8., 0.), (13., -10.), (20., 10.), (25., 0.), (34., 0.)] {
        cairo_line_to(cr, x, y + dy)
    }
    cairo_stroke(cr);
}
unsafe extern "C" fn no_bus_close(_: P, l: P) -> i32 {
    g_main_loop_quit(l);
    1
}
pub fn run() {
    unsafe {
        let background = std::env::args().any(|s| s == "--background");
        let preview = std::env::var_os("PULSE_GUARD_PREVIEW").is_some();
        let Some(bus) = (if preview {
            Some(nil())
        } else {
            tray::primary(background)
        }) else {
            return;
        };
        let main_loop = g_main_loop_new(nil(), 0);
        let (tx, rx) = mpsc::sync_channel(3);
        let mut guard = pulse_guard_core::guard::Guard::default();
        if let Some(settings) = super::config::load() {
            super::config::apply(&mut guard, settings)
        } else {
            guard.invalid_settings = true
        }
        HIDDEN.store(background && !bus.is_null(), Ordering::Relaxed);
        thread::spawn(move || {
            let mut sampler = Sampler::new();
            loop {
                let now = Instant::now();
                let hidden = HIDDEN.load(Ordering::Relaxed);
                if tx
                    .send(sampler.sample(if hidden {
                        Mode::Background
                    } else {
                        Mode::Foreground
                    }))
                    .is_err()
                {
                    break;
                }
                let interval = Duration::from_millis(if hidden {
                    super::config::INTERVAL.load(Ordering::Relaxed)
                } else {
                    1000
                });
                thread::sleep(interval.saturating_sub(now.elapsed()));
            }
        });
        let data = Box::into_raw(Box::new(Session {
            updates: crate::platform::updates::Updates::load(),
            bus,
            main_loop,
            ui: nil(),
            rx,
            history: History::default(),
            guard,
        })) as P;
        if !bus.is_null() {
            tray::install(bus, data, main_loop);
        }
        g_timeout_add(500, tick, data);
        if !background || bus.is_null() {
            show(data)
        }
        g_main_loop_run(main_loop);
    }
}
unsafe fn build(session: &mut Session) -> P {
    let main_loop = session.main_loop;
    adw_init();
    let css = gtk_css_provider_new();
    gtk_css_provider_load_from_data(css, c(include_str!("style.css")).as_ptr(), -1);
    gtk_style_context_add_provider_for_display(gdk_display_get_default(), css, 600);
    let win = gtk_window_new();
    let preview = std::env::var_os("PULSE_GUARD_PREVIEW").is_some();
    gtk_window_set_title(
        win,
        c(if preview {
            concat!("Pulse Guard · ", env!("CARGO_PKG_VERSION"), " Preview")
        } else {
            "Pulse Guard"
        })
        .as_ptr(),
    );
    adw_style_manager_set_color_scheme(adw_style_manager_get_default(), 4);
    gtk_window_set_default_size(win, 1240, 820);
    let shell = gtk_box_new(1, 0);
    gtk_window_set_child(win, shell);
    let web = nil();
    let root = row(shell, 1, 0);
    gtk_widget_set_vexpand(root, 1);
    gtk_widget_set_visible(root, 0);
    class(root, "page");

    let head = row(root, 0, 8);
    class(head, "top");
    let back = button(head, "‹  Dashboard");
    class(back, "switch");
    gtk_widget_set_visible(back, web::available() as i32);
    let logo = gtk_drawing_area_new();
    gtk_widget_set_size_request(logo, 35, 32);
    gtk_box_append(head, logo);
    gtk_drawing_area_set_draw_func(logo, brand, nil(), nil());
    label(head, "Pulse Guard", "brand");
    let top = ["Performance", "Processes", "Hardware", "Guard", "Updates"].map(|s| button(head, s));
    let filler = label(head, "", "caption");
    gtk_widget_set_hexpand(filler, 1);
    let status = label(head, "Sampling…", "status");
    let live = button(head, "Return to live");
    gtk_widget_set_visible(live, 0);
    let content = row(root, 0, 0);
    gtk_widget_set_vexpand(content, 1);
    let side = row(content, 1, 8);
    class(side, "side");
    label(side, "RESOURCES", "eyebrow");
    let mut numbers = [nil(); 5];
    let mut cards = numbers;
    let mut minis = numbers;
    for i in [0, 1, 4, 2, 3] {
        let w = button(side, "");
        cards[i] = w;
        class(w, "tile");
        class(w, &format!("metric{i}"));
        let inner = gtk_box_new(0, 13);
        gtk_button_set_child(w, inner);
        let preview = gtk_drawing_area_new();
        gtk_widget_set_size_request(preview, 78, 52);
        gtk_box_append(inner, preview);
        minis[i] = preview;
        let text = row(inner, 1, 3);
        label(text, TITLES[i], "resource");
        numbers[i] = label(text, "—", "small");
        gtk_widget_set_size_request(numbers[i], 108, -1);
    }
    let foot = label(side, "", "foot");
    let nav = row(side, 1, 3);
    class(nav, "utility");
    let [relief, settings] = [
        ("drive-harddisk-symbolic", "Memory relief"),
        ("preferences-system-symbolic", "Settings"),
    ]
    .map(|(icon, title)| {
        let b = button(nav, "");
        let box_ = gtk_box_new(0, 12);
        gtk_button_set_child(b, box_);
        gtk_box_append(box_, gtk_image_new_from_icon_name(c(icon).as_ptr()));
        label(box_, title, "navtext");
        b
    });
    label(
        side,
        &format!(
            "v{}    ·    {}",
            crate::platform::updates::VERSION,
            if session.bus.is_null() {
                "Close to quit"
            } else {
                "Close to tray"
            }
        ),
        "foot",
    );
    let preferences = preferences::Preferences::build(content, &session.guard);
    let tabs = [top[0], top[1], top[2], top[3], top[4], relief, settings];
    let controls = controls::Controls::build(content, std::mem::take(&mut session.updates));
    gtk_widget_set_vexpand(foot, 1);
    let startup = preferences.startup;
    if preview {
        gtk_widget_set_sensitive(startup, 0);
        gtk_button_set_label(startup, c("Startup disabled in preview").as_ptr());
    } else {
        startup_label(startup, crate::platform::startup::enabled());
    }
    let quit = preferences.quit;
    class(quit, "quit");
    let mut dash = dashboard::Dashboard::build(content);
    dash.guard = std::mem::take(&mut session.guard);
    let performance = row(content, 1, 14);
    gtk_widget_set_visible(performance, 0);
    class(performance, "main");
    gtk_widget_set_hexpand(performance, 1);
    let info = row(performance, 0, 16);
    let title = label(info, "CPU", "titlebig");
    let model = label(info, "", "model");
    gtk_label_set_ellipsize(model, 3);
    gtk_label_set_xalign(model, 1.);
    gtk_widget_set_hexpand(model, 1);
    let mut labels = [nil(); 2];
    let mut readings = labels;
    let mut ceilings = labels;
    let graphs = std::array::from_fn(|j| {
        let panel = row(performance, 1, 8);
        class(panel, "plot");
        gtk_widget_set_vexpand(panel, 1);
        let hdr = row(panel, 0, 14);
        labels[j] = label(hdr, "", "resource");
        readings[j] = label(hdr, "", "reading");
        ceilings[j] = label(hdr, "", "small");
        gtk_widget_set_hexpand(ceilings[j], 1);
        gtk_label_set_xalign(ceilings[j], 1.);
        let chart = gtk_drawing_area_new();
        gtk_widget_set_size_request(chart, 420, 122);
        gtk_widget_set_vexpand(chart, 1);
        gtk_box_append(panel, chart);
        chart
    });
    let axis = label(performance, "", "small");
    let facts = row(performance, 0, 12);
    gtk_box_set_homogeneous(facts, 1);
    let mut keys = [nil(); 4];
    let stats = std::array::from_fn(|k| {
        let col = row(facts, 1, 5);
        class(col, "fact");
        keys[k] = label(col, "", "small");
        label(col, "", "factval")
    });
    let table = row(content, 1, 12);
    class(table, "main");
    gtk_widget_set_hexpand(table, 1);
    gtk_widget_set_visible(table, 0);
    let tools = row(table, 0, 6);
    let search = gtk_search_entry_new();
    gtk_widget_set_hexpand(search, 1);
    gtk_box_append(tools, search);
    label(tools, "Sort by", "dim-label");
    let sorts = ["CPU", "Memory", "Disk I/O"].map(|s| button(tools, s));
    let relief_title = row(table, 1, 4);
    let footer = row(table, 0, 5);
    gtk_widget_set_size_request(footer, -1, 40);
    let heading = label(footer, "", "dim-label");
    gtk_widget_set_hexpand(heading, 1);
    let pages = [button(footer, "‹"), button(footer, "›")];
    for w in pages {
        gtk_widget_set_visible(w, 0);
    }

    let proc = processes::Processes::build(table, relief_title);
    let scroll = gtk_scrolled_window_new();
    class(scroll, "panel");
    gtk_widget_set_vexpand(scroll, 1);
    gtk_box_append(table, scroll);
    let body = gtk_label_new(nil());
    class(body, "table");
    gtk_label_set_selectable(body, 1);
    gtk_label_set_yalign(body, 0.);
    gtk_label_set_xalign(body, 0.);
    gtk_label_set_wrap(body, 1);
    gtk_scrolled_window_set_child(scroll, body);
    // One process-lifetime allocation keeps callback pointers stable until exit.
    let actions = [dash.alert, dash.review, dash.test];
    let ring = dash.ring;
    let data = Box::into_raw(Box::new(Ui {
        web,
        shell,
        side,
        native: root,
        back,
        win,
        main_loop,
        startup,
        quit,
        history: std::mem::take(&mut session.history),
        chosen: None,
        metric: 0,
        sort: 0,
        view: 3,
        dash,
        performance,
        table,
        proc,
        hardware: scroll,
        title,
        model,
        graphs,
        labels,
        readings,
        ceilings,
        keys,
        stats,
        minis,
        cards,
        numbers,

        sorts,
        status,

        live,

        axis,
        tools,
        search,
        body,
        tabs,
        preferences,
        controls,
        heading,
        pages,
        page: 0,
    })) as P;

    (*(data as *const Ui)).controls.connect_all(data);
    let process_ui = &(*(data as *const Ui)).proc;
    for w in cards
        .into_iter()
        .chain(sorts)
        .chain(tabs)
        .chain(pages)
        .chain(process_ui.rows)
        .chain([process_ui.end, process_ui.cancel, process_ui.confirm])
        .chain([
            live,
            back,
            startup,
            quit,
            (*(data as *const Ui)).preferences.apply,
            (*(data as *const Ui)).preferences.reset,
        ])
        .chain(actions)
    {
        connect(w, "clicked", action as P, data)
    }
    gtk_drawing_area_set_draw_func(ring, dashboard::gauge, data, nil());
    connect(search, "search-changed", action as P, data);
    for chart in graphs.into_iter().chain(minis) {
        gtk_drawing_area_set_draw_func(chart, draw, data, nil());
    }
    for chart in graphs {
        let click = gtk_gesture_click_new();
        connect(click, "pressed", choose as P, data);
        gtk_widget_add_controller(chart, click);
    }
    if !session.bus.is_null() {
        connect(win, "close-request", close as P, data);
    } else {
        connect(win, "close-request", no_bus_close as P, main_loop);
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plot_units() {
        assert_eq!(value(4, 0, Some(9.)), "9.0%");
        assert_eq!(value(4, 1, Some(1073741824.)), "1.0 GiB");
        assert_eq!(value(3, 1, Some(1024.)), "1.0 KiB/s");
    }
    #[test]
    fn percent_range() {
        for i in [0, 4] {
            assert_eq!(scale(&History::default(), i, 0), 100.)
        }
    }
}
