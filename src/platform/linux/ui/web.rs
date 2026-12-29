//! The embedded page receives snapshots, with no HTTP server on Linux.
//! Page requests can navigate to existing GTK controls but cannot confirm
//! termination, change settings or invoke an installation.
use super::*;
extern "C" {
    fn webkit_web_view_get_type() -> usize;
    fn webkit_network_session_new_ephemeral() -> P;
    fn webkit_web_context_new() -> P;
    fn g_object_new(kind: usize, property: Str, ...) -> P;
    fn g_object_unref(object: P);
    fn webkit_web_view_terminate_web_process(view: P);
    #[cfg(target_env = "gnu")]
    fn malloc_trim(pad: usize) -> i32;
    fn webkit_web_view_load_html(view: P, html: Str, base: Str);
    fn webkit_web_view_get_title(view: P) -> Str;
    fn webkit_web_view_evaluate_javascript(
        view: P,
        script: Str,
        len: isize,
        world: Str,
        source: Str,
        cancel: P,
        callback: P,
        data: P,
    );
    fn webkit_web_view_get_settings(view: P) -> P;
    fn webkit_settings_set_enable_html5_local_storage(settings: P, enabled: i32);
    fn webkit_settings_set_hardware_acceleration_policy(settings: P, policy: i32);
}
pub const HOME: usize = 7;
// Ubuntu can block the user namespace mapping WebKit needs. Probe it
// before creating a web view, since a failure inside WebKit aborts GTK.
pub fn available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let ok = std::process::Command::new("/usr/bin/unshare")
            .args(["--user", "--map-root-user", "/usr/bin/true"])
            .output()
            .is_ok_and(|o| o.status.success());
        if !ok {
            eprintln!("WebKit isolation unavailable. Using the GTK dashboard.");
        }
        ok
    })
}
pub unsafe fn build(parent: P, history: &History) -> P {
    // Default WebKit sessions outlive their widgets and cache idle helpers.
    // Give each dashboard its own context and in-memory network session.
    let context = webkit_web_context_new();
    let session = webkit_network_session_new_ephemeral();
    let view = g_object_new(
        webkit_web_view_get_type(),
        c("web-context").as_ptr(),
        context,
        c("network-session").as_ptr(),
        session,
        std::ptr::null::<std::ffi::c_char>(),
    );
    g_object_unref(session);
    g_object_unref(context);
    let cfg = webkit_web_view_get_settings(view);
    webkit_settings_set_enable_html5_local_storage(cfg, 0);
    // Software rendering avoids reserving the dedicated graphics device.
    webkit_settings_set_hardware_acceleration_policy(cfg, 2);
    gtk_widget_set_vexpand(view, 1);
    gtk_widget_set_hexpand(view, 1);
    gtk_box_append(parent, view);
    webkit_web_view_load_html(
        view,
        c(&crate::dashboard::restored_page(history)).as_ptr(),
        std::ptr::null(),
    );
    view
}
pub unsafe fn push(u: &Ui, frame: &Frame) {
    let mut json =
        crate::dashboard::sample(frame, &u.dash.guard, u.controls.updates.offer.is_some());
    if std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11") {
        json.pop();
        json.push_str(",\"x11\":true}")
    }
    let js = c(&format!("window.receive && window.receive({json})"));
    webkit_web_view_evaluate_javascript(
        u.web,
        js.as_ptr(),
        -1,
        std::ptr::null(),
        std::ptr::null(),
        nil(),
        nil(),
        nil(),
    );
}
unsafe extern "C" fn request(view: P, _spec: P, data: P) {
    let ptr = webkit_web_view_get_title(view);
    if ptr.is_null() {
        return;
    }
    let title = CStr::from_ptr(ptr).to_string_lossy().into_owned();
    let parts = title.split('/').collect::<Vec<_>>();
    let u = &mut *(data as *mut Ui);
    if view != u.web || u.view != HOME {
        return;
    }
    let tasks = u.history.0.back().map_or(&[][..], |f| f.tasks.as_slice());
    let mut selected = None;
    let page = match parts.as_slice() {
        ["pg", _, "ready"] => {
            u.render();
            return;
        }
        ["pg", _, "guard"] => 3,
        ["pg", _, "settings"] => 6,
        ["pg", _, "updates"] => 4,
        ["pg", _, "relief"] => {
            u.controls.refresh_windows(tasks);
            5
        }
        ["pg", _, "classic", i] => {
            let Some(k) = i.parse::<usize>().ok().filter(|v| *v < 5) else {
                return;
            };
            u.metric = k;
            0
        }
        ["pg", _, "end", pid, start] => {
            let (Ok(pid), Ok(start)) = (pid.parse::<u32>(), start.parse::<u64>()) else {
                return;
            };
            let Some(task) = tasks.iter().find(|p| p.pid == pid && p.start == start) else {
                return;
            };
            selected = Some(task.clone());
            1
        }
        _ => return,
    };
    u.view = page;
    u.chosen = None;
    u.page = 0;
    if let Some(task) = selected {
        gtk_editable_set_text(u.search, c(&task.pid.to_string()).as_ptr());
        u.proc.review(task);
    }
    u.render();
}
pub unsafe fn connect_view(view: P, data: P) {
    connect(view, "notify::title", request as P, data)
}

// Called after detaching the view from Ui, so late title callbacks are ignored.
pub unsafe fn release(parent: P, view: P) {
    webkit_web_view_terminate_web_process(view);
    gtk_box_remove(parent, view);
    // Allow GTK to finish disposing its buffers before returning free pages.
    #[cfg(target_env = "gnu")]
    g_timeout_add(750, trim_hidden, nil());
}
#[cfg(target_env = "gnu")]
unsafe extern "C" fn trim_hidden(_: P) -> i32 {
    if HIDDEN.load(Ordering::Relaxed) {
        malloc_trim(0);
    }
    0
}
