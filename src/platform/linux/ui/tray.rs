// StatusNotifierItem on the session bus. GIO dispatches all callbacks on
// GTK's main thread. The exported objects live until the application exits.
use super::*;
const NAME: &str = "io.github.PulseGuard.Monitor";
const ITEM: &str = "org.kde.StatusNotifierItem";
const WATCH: &str = "org.kde.StatusNotifierWatcher";
const XML: &str = r#"<node><interface name="org.kde.StatusNotifierItem">
<property name="Id" type="s" access="read"/>
<property name="Title" type="s" access="read"/>
<property name="Status" type="s" access="read"/>
<property name="Category" type="s" access="read"/>
<property name="IconName" type="s" access="read"/>
<property name="IconPixmap" type="a(iiay)" access="read"/>
<property name="Menu" type="o" access="read"/>
<property name="ItemIsMenu" type="b" access="read"/>
<method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="SecondaryActivate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
</interface></node>"#;
#[repr(C)]
struct VTable {
    method: unsafe extern "C" fn(P, Str, Str, Str, Str, P, P, P),
    get: unsafe extern "C" fn(P, Str, Str, Str, Str, P, P) -> P,
    set: usize,
    padding: [usize; 8],
}
static VTABLE: VTable = VTable {
    method: activate,
    get: property,
    set: 0,
    padding: [0; 8],
};
extern "C" {
    fn g_bus_get_sync(bus: i32, cancel: P, err: P) -> P;
    fn g_dbus_connection_call_sync(
        bus: P,
        dest: Str,
        path: Str,
        iface: Str,
        method: Str,
        args: P,
        reply: P,
        flags: u32,
        timeout: i32,
        cancel: P,
        err: P,
    ) -> P;
    fn g_dbus_connection_call(
        bus: P,
        dest: Str,
        path: Str,
        iface: Str,
        method: Str,
        args: P,
        reply: P,
        flags: u32,
        timeout: i32,
        cancel: P,
        cb: P,
        data: P,
    );
    fn g_bus_watch_name_on_connection(
        bus: P,
        name: Str,
        flags: u32,
        up: P,
        down: P,
        data: P,
        free: P,
    ) -> u32;
    fn g_dbus_node_info_new_for_xml(xml: Str, err: P) -> P;
    fn g_dbus_node_info_lookup_interface(node: P, name: Str) -> P;
    fn g_dbus_connection_register_object(
        bus: P,
        path: Str,
        iface: P,
        table: *const VTable,
        data: P,
        free: P,
        err: P,
    ) -> u32;
    fn g_dbus_method_invocation_return_value(inv: P, v: P);
    fn g_variant_parse(ty: P, text: Str, end: P, endptr: P, err: P) -> P;
    fn g_variant_new_string(s: Str) -> P;
    fn g_variant_new_object_path(s: Str) -> P;
    fn g_variant_new_boolean(b: i32) -> P;
    fn g_variant_get_child_value(v: P, n: usize) -> P;
    fn g_variant_get_uint32(v: P) -> u32;
    fn g_variant_unref(v: P);
    fn g_variant_ref_sink(v: P) -> P;
    fn g_variant_ref(v: P) -> P;
    fn dbusmenu_server_new(path: Str) -> P;
    fn dbusmenu_server_set_root(server: P, root: P);
    fn dbusmenu_menuitem_new() -> P;
    fn dbusmenu_menuitem_property_set(item: P, key: Str, value: Str) -> i32;
    fn dbusmenu_menuitem_child_append(parent: P, child: P) -> i32;
}
unsafe fn variant(txt: &str) -> P {
    g_variant_parse(nil(), c(txt).as_ptr(), nil(), nil(), nil())
}
unsafe fn call(bus: P, dest: &str, path: &str, iface: &str, method: &str, args: &str) -> P {
    let v = variant(args);
    let out = g_dbus_connection_call_sync(
        bus,
        c(dest).as_ptr(),
        c(path).as_ptr(),
        c(iface).as_ptr(),
        c(method).as_ptr(),
        v,
        nil(),
        0,
        2500,
        nil(),
        nil(),
    );
    g_variant_unref(v);
    out
}
// Return None when a running monitor already owns the name.
pub unsafe fn primary(background: bool) -> Option<P> {
    let bus = g_bus_get_sync(2, nil(), nil());
    if bus.is_null() {
        return Some(bus);
    }
    let reply = call(
        bus,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "RequestName",
        &format!("('{NAME}', uint32 4)"),
    );
    if reply.is_null() {
        return Some(nil());
    }
    let child = g_variant_get_child_value(reply, 0);
    let code = g_variant_get_uint32(child);
    g_variant_unref(child);
    g_variant_unref(reply);
    if code == 1 || code == 4 {
        return Some(bus);
    }
    if !background {
        let r = call(bus, NAME, "/StatusNotifierItem", ITEM, "Activate", "(0,0)");
        if !r.is_null() {
            g_variant_unref(r)
        } else {
            eprintln!("Pulse is starting. Try opening it again.")
        }
    }
    None
}
unsafe extern "C" fn appeared(bus: P, _: Str, _: Str, _: P) {
    let args = variant("('/StatusNotifierItem',)");
    g_dbus_connection_call(
        bus,
        c(WATCH).as_ptr(),
        c("/StatusNotifierWatcher").as_ptr(),
        c(WATCH).as_ptr(),
        c("RegisterStatusNotifierItem").as_ptr(),
        args,
        nil(),
        0,
        5000,
        nil(),
        nil(),
        nil(),
    );
    g_variant_unref(args)
}
unsafe extern "C" fn vanished(_: P, _: Str, _: P) {}
struct Tray {
    ui: P,
    pixels: P,
}
unsafe extern "C" fn activate(_: P, _: Str, _: Str, _: Str, _: Str, _: P, inv: P, data: P) {
    show((*(data as *const Tray)).ui);
    g_dbus_method_invocation_return_value(inv, nil());
}
unsafe extern "C" fn property(_: P, _: Str, _: Str, _: Str, name: Str, _: P, data: P) -> P {
    let s = match CStr::from_ptr(name).to_bytes() {
        b"Id" => "pulse-guard",
        b"Title" => "Pulse Guard",
        b"Status" => "Active",
        b"Category" => "SystemServices",
        b"Menu" => return g_variant_new_object_path(c("/Menu").as_ptr()),
        b"ItemIsMenu" => return g_variant_new_boolean(1),
        b"IconPixmap" => return g_variant_ref((*(data as *const Tray)).pixels),
        _ => "",
    };
    g_variant_new_string(c(s).as_ptr())
}
// A small mint waveform in StatusNotifier's ARGB byte order.
fn icon() -> String {
    let mut bytes = vec![];
    let pts = [
        (2., 16.),
        (8., 16.),
        (12., 6.),
        (19., 26.),
        (24., 16.),
        (30., 16.),
    ];
    for y in 0..32 {
        for x in 0..32 {
            let mut coverage = 0;
            for i in 0..4 {
                for j in 0..4 {
                    let px = x as f64 + (i as f64 + 0.5) / 4.;
                    let py = y as f64 + (j as f64 + 0.5) / 4.;
                    if pts.windows(2).any(|p| {
                        let (a, b) = p[0];
                        let dx = p[1].0 - a;
                        let dy = p[1].1 - b;
                        let t =
                            (((px - a) * dx + (py - b) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                        (a + t * dx - px).powi(2) + (b + t * dy - py).powi(2) < 3.5
                    }) {
                        coverage += 1
                    }
                }
            }
            bytes.extend([coverage * 255 / 16, 100, 238, 192]);
        }
    }
    format!("@a(iiay) [(32,32,{bytes:?})]")
}
unsafe extern "C" fn open_menu(_: P, _: u32, data: P) {
    show(data)
}
unsafe extern "C" fn quit_menu(_: P, _: u32, data: P) {
    g_main_loop_quit(data)
}
pub unsafe fn install(bus: P, ui: P, main_loop: P) {
    let pixels = variant(&icon());
    if pixels.is_null() {
        eprintln!("Tray image unavailable");
        return;
    }
    let data = Box::into_raw(Box::new(Tray {
        ui,
        pixels: g_variant_ref_sink(pixels),
    })) as P;
    let node = g_dbus_node_info_new_for_xml(c(XML).as_ptr(), nil());
    let info = g_dbus_node_info_lookup_interface(node, c(ITEM).as_ptr());
    if g_dbus_connection_register_object(
        bus,
        c("/StatusNotifierItem").as_ptr(),
        info,
        &VTABLE,
        data,
        nil(),
        nil(),
    ) == 0
    {
        eprintln!("Tray registration failed");
        return;
    }
    let server = dbusmenu_server_new(c("/Menu").as_ptr());
    let root = dbusmenu_menuitem_new();
    for (title, handler, arg) in [
        ("Show Pulse Guard", open_menu as P, ui),
        ("Quit Pulse Guard", quit_menu as P, main_loop),
    ] {
        let item = dbusmenu_menuitem_new();
        dbusmenu_menuitem_property_set(item, c("label").as_ptr(), c(title).as_ptr());
        connect(item, "item-activated", handler, arg);
        dbusmenu_menuitem_child_append(root, item);
    }
    dbusmenu_server_set_root(server, root);
    g_bus_watch_name_on_connection(
        bus,
        c(WATCH).as_ptr(),
        0,
        appeared as P,
        vanished as P,
        nil(),
        nil(),
    );
}
