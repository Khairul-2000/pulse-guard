fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    for lib in [
        "gtk-4.so.1",
        "webkitgtk-6.0.so.4",
        "adwaita-1.so.0",
        "glib-2.0.so.0",
        "gio-2.0.so.0",
        "dbusmenu-glib.so.4",
        "gobject-2.0.so.0",
        "cairo.so.2",
    ] {
        println!("cargo:rustc-link-arg-bin=pulse-guard=-l:lib{}", lib);
    }
}
