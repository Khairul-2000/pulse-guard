// Windows x64 tray. All HWND operations run on the dashboard server thread.
use super::wide;
use std::{
    cell::Cell,
    io,
    mem::{size_of, zeroed},
    ptr,
};
type H = isize;
type W = *const u16;
const CALLBACK: u32 = 0x8001;
const OPEN: u32 = 0x8002;
const CLASS: &str = "PulseGuard.Monitor.Windows";
#[repr(C)]
struct Class {
    style: u32,
    proc: unsafe extern "system" fn(H, u32, usize, isize) -> isize,
    extra: i32,
    window_extra: i32,
    instance: H,
    icon: H,
    cursor: H,
    brush: H,
    menu: W,
    name: W,
}
#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Msg {
    window: H,
    id: u32,
    w: usize,
    l: isize,
    time: u32,
    point: Point,
    private: u32,
}
#[repr(C)]
struct Icon {
    size: u32,
    window: H,
    id: u32,
    flags: u32,
    message: u32,
    icon: H,
    tip: [u16; 128],
    state: u32,
    mask: u32,
    info: [u16; 256],
    timeout: u32,
    title: [u16; 64],
    kind: u32,
    guid: [u8; 16],
    balloon: H,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: W) -> H;
}
#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: W, name: W) -> H;
    fn RegisterClassW(class: *const Class) -> u16;
    fn RegisterWindowMessageW(s: W) -> u32;
    fn CreateWindowExW(
        ex: u32,
        class: W,
        name: W,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        instance: H,
        data: H,
    ) -> H;
    fn DefWindowProcW(w: H, id: u32, a: usize, b: isize) -> isize;
    fn DestroyWindow(w: H) -> i32;
    fn LoadIconW(instance: H, name: W) -> H;
    fn LoadImageW(instance: H, name: W, kind: u32, w: i32, h: i32, flags: u32) -> H;
    fn PostMessageW(w: H, id: u32, a: usize, b: isize) -> i32;
    fn PeekMessageW(m: *mut Msg, w: H, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(menu: H, flags: u32, id: usize, text: W) -> i32;
    fn DestroyMenu(menu: H) -> i32;
    fn SetForegroundWindow(w: H) -> i32;
    fn GetCursorPos(p: *mut Point) -> i32;
    fn TrackPopupMenu(menu: H, flags: u32, x: i32, y: i32, reserved: i32, w: H, rect: H) -> i32;
    fn MessageBoxW(w: H, text: W, title: W, kind: u32) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(action: u32, icon: *const Icon) -> i32;
    fn ShellExecuteW(w: H, operation: W, file: W, args: W, dir: W, show: i32) -> H;
}
thread_local! {
 static ACTION:Cell<i32>=const{Cell::new(0)};
 static RESTART:Cell<u32>=const{Cell::new(0)};
}
fn copy<const N: usize>(buf: &mut [u16; N], s: &str) {
    for (dst, ch) in buf[..N - 1].iter_mut().zip(s.encode_utf16()) {
        *dst = ch
    }
}
unsafe extern "system" fn procedure(w: H, id: u32, a: usize, b: isize) -> isize {
    let action = match id {
        OPEN => 1,
        0x10 => 2, // WM_CLOSE
        CALLBACK if matches!(b, 0x202 | 0x405) => 1,
        CALLBACK if b == 0x205 => {
            let mut pt = Point::default();
            GetCursorPos(&mut pt);
            let menu = CreatePopupMenu();
            AppendMenuW(menu, 0, 1, wide("Open Pulse Guard").as_ptr());
            AppendMenuW(menu, 0, 2, wide("Quit Pulse Guard").as_ptr());
            SetForegroundWindow(w);
            let chosen = TrackPopupMenu(menu, 0x102, pt.x, pt.y, 0, w, 0);
            DestroyMenu(menu);
            PostMessageW(w, 0, 0, 0);
            chosen
        }
        _ if id != 0 && id == RESTART.with(Cell::get) => 3,
        _ => return DefWindowProcW(w, id, a, b),
    };
    if action != 0 {
        ACTION.with(|v| v.set(action))
    }
    0
}
pub fn error(text: &str) {
    unsafe {
        MessageBoxW(0, wide(text).as_ptr(), wide("Pulse Guard").as_ptr(), 0x10);
    }
}
pub struct Tray {
    icon: Icon,
}
impl Tray {
    pub fn start(hidden: bool) -> io::Result<Option<Self>> {
        unsafe {
            let name = wide(CLASS);
            let other = FindWindowW(name.as_ptr(), ptr::null());
            if other != 0 {
                if !hidden {
                    PostMessageW(other, OPEN, 0, 0);
                }
                return Ok(None);
            }
            let instance = GetModuleHandleW(ptr::null());
            let class = Class {
                style: 0,
                proc: procedure,
                extra: 0,
                window_extra: 0,
                instance,
                icon: 0,
                cursor: 0,
                brush: 0,
                menu: ptr::null(),
                name: name.as_ptr(),
            };
            if RegisterClassW(&class) == 0 {
                return Err(io::Error::last_os_error());
            }
            RESTART.with(|v| v.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())));
            let window = CreateWindowExW(
                0,
                name.as_ptr(),
                name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instance,
                0,
            );
            if window == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut icon: Icon = zeroed();
            icon.size = size_of::<Icon>() as u32;
            icon.window = window;
            icon.id = 1;
            icon.flags = 7;
            icon.message = CALLBACK;
            copy(
                &mut icon.tip,
                concat!("Pulse Guard ", env!("CARGO_PKG_VERSION"), " · Monitoring"),
            );
            if let Ok(exe) = std::env::current_exe() {
                let path = exe.with_file_name("pulse-guard.ico");
                icon.icon = LoadImageW(0, wide(&path.to_string_lossy()).as_ptr(), 1, 32, 32, 0x10)
            }
            if icon.icon == 0 {
                icon.icon = LoadIconW(0, 32512usize as W)
            }
            let tray = Self { icon };
            if Shell_NotifyIconW(0, &tray.icon) == 0 {
                return Err(io::Error::other(
                    "Could not create the notification icon. Please restart Pulse Guard.",
                ));
            }
            if !hidden {
                ACTION.with(|v| v.set(1))
            }
            Ok(Some(tray))
        }
    }
    pub fn pump(&self, url: &str) -> bool {
        unsafe {
            let mut m: Msg = zeroed();
            while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 {
                DispatchMessageW(&m);
            }
            match ACTION.with(|v| v.replace(0)) {
                1 => {
                    if ShellExecuteW(
                        0,
                        wide("open").as_ptr(),
                        wide(url).as_ptr(),
                        ptr::null(),
                        ptr::null(),
                        1,
                    ) <= 32
                    {
                        error(&format!("Open this address in a local browser:\n{url}"));
                    }
                }
                2 => return false,
                3 => {
                    Shell_NotifyIconW(0, &self.icon);
                }
                _ => {}
            }
        }
        true
    }
    pub fn notify(&self, title: &str, text: &str) {
        unsafe {
            let mut icon: Icon = zeroed();
            icon.size = size_of::<Icon>() as u32;
            icon.window = self.icon.window;
            icon.id = self.icon.id;
            icon.flags = 16;
            icon.kind = 2;
            copy(&mut icon.title, title);
            copy(&mut icon.info, text);
            Shell_NotifyIconW(1, &icon);
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(2, &self.icon);
            DestroyWindow(self.icon.window);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_abi() {
        assert_eq!(size_of::<Icon>(), 976);
        assert_eq!(size_of::<Class>(), 72);
        assert_eq!(size_of::<Msg>(), 48);
    }
}
