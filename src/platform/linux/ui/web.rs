//! The embedded page receives snapshots, with no HTTP server on Linux.
//! Page requests can navigate to existing GTK controls but cannot confirm
//! termination, change settings or invoke an installation.
use super::*;
extern "C" {
    fn g_object_new(kind: usize, property: Str, ...) -> P;
    fn g_object_unref(object: P);
    fn dlopen(file: Str, flags: i32) -> P;
    fn dlsym(handle: P, name: Str) -> P;
}

// Resolve the WebKitGTK 6 ABI only when a dashboard is needed. The
// process owns the handle for its lifetime: GObject types registered by
// WebKit may still reference its code after the last view is released.
macro_rules! webkit_api {
    ($($name:ident : ($($arg:ty),*) -> $ret:ty;)+) => {
        struct WebKit {
            $($name: unsafe extern "C" fn($($arg),*) -> $ret,)+
        }
        impl WebKit {
            unsafe fn load() -> Option<Self> {
                let handle = dlopen(c("libwebkitgtk-6.0.so.4").as_ptr(), 2); // RTLD_NOW
                if handle.is_null() { return None; }
                Some(Self {
                    $($name: {
                        let ptr = dlsym(handle, c(stringify!($name)).as_ptr());
                        if ptr.is_null() { return None; }
                        std::mem::transmute::<P, unsafe extern "C" fn($($arg),*) -> $ret>(ptr)
                    },)+
                })
            }
        }
    };
}
webkit_api! {
    webkit_web_view_get_type: () -> usize;
    webkit_network_session_new_ephemeral: () -> P;
    webkit_web_context_new: () -> P;
    webkit_web_view_terminate_web_process: (P) -> ();
    webkit_web_view_load_html: (P, Str, Str) -> ();
    webkit_web_view_get_title: (P) -> Str;
    webkit_web_view_evaluate_javascript: (P, Str, isize, Str, Str, P, P, P) -> ();
    webkit_web_view_get_settings: (P) -> P;
    webkit_settings_set_enable_html5_local_storage: (P, i32) -> ();
    webkit_settings_set_hardware_acceleration_policy: (P, i32) -> ();
}
static API: std::sync::OnceLock<Option<WebKit>> = std::sync::OnceLock::new();
fn api() -> &'static WebKit {
    API.get()
        .and_then(Option::as_ref)
        .expect("live view requires WebKit")
}
pub const HOME: usize = 7;
// Ubuntu can block the user namespace mapping WebKit needs. Probe it
// before creating a web view, since a failure inside WebKit aborts GTK.
pub fn available() -> bool {
    API.get_or_init(|| {
        let ok = std::process::Command::new("/usr/bin/unshare")
            .args(["--user", "--map-root-user", "/usr/bin/true"])
            .output()
            .is_ok_and(|o| o.status.success());
        let loaded = if ok { unsafe { WebKit::load() } } else { None };
        if loaded.is_none() {
            eprintln!("WebKit or its isolation unavailable. Using the GTK dashboard.");
        }
        loaded
    })
    .is_some()
}
pub unsafe fn build(parent: P, history: &History) -> P {
    // Default WebKit sessions outlive their widgets and cache idle helpers.
    // Give each dashboard its own context and in-memory network session.
    let context = (api().webkit_web_context_new)();
    let session = (api().webkit_network_session_new_ephemeral)();
    let view = g_object_new(
        (api().webkit_web_view_get_type)(),
        c("web-context").as_ptr(),
        context,
        c("network-session").as_ptr(),
        session,
        std::ptr::null::<std::ffi::c_char>(),
    );
    g_object_unref(session);
    g_object_unref(context);
    let cfg = (api().webkit_web_view_get_settings)(view);
    (api().webkit_settings_set_enable_html5_local_storage)(cfg, 0);
    // Software rendering avoids reserving the dedicated graphics device.
    (api().webkit_settings_set_hardware_acceleration_policy)(cfg, 2);
    gtk_widget_set_vexpand(view, 1);
    gtk_widget_set_hexpand(view, 1);
    gtk_box_append(parent, view);
    (api().webkit_web_view_load_html)(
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
    (api().webkit_web_view_evaluate_javascript)(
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
    let ptr = (api().webkit_web_view_get_title)(view);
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
    (api().webkit_web_view_terminate_web_process)(view);
    gtk_box_remove(parent, view);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_symbols_are_available() {
        // Exercise all runtime bindings without opening a GUI.
        assert!(unsafe { WebKit::load() }.is_some());
    }
}
