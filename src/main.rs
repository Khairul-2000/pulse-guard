#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
mod dashboard;
use pulse_guard_core::{engine, Collector, Mode};
use std::{thread, time::Duration};
#[cfg(target_os = "linux")]
#[path = "platform/linux/mod.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "platform/windows/mod.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "platform/macos.rs"]
mod platform;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
compile_error!(
    "Unsupported platform for the Pulse Guard app. Build the shared library with --lib."
);

fn snapshot(mut sampler: impl Collector) {
    sampler.sample(Mode::Foreground);
    thread::sleep(Duration::from_secs(1));
    let f = sampler.sample(Mode::Foreground);
    println!(
        "CPU {}   Memory {}   Disk {}   Network {}\n{}",
        engine::pct(f.values[0]),
        engine::pct(f.values[1]),
        engine::rate(f.values[2]),
        engine::rate(f.values[3]),
        f.devices
    );
    #[cfg(target_os = "linux")]
    println!("{} processes", f.tasks.len());
    #[cfg(not(target_os = "linux"))]
    if f.values[0].is_none() || f.values[1].is_none() {
        eprintln!("Incomplete CPU or memory snapshot.");
        std::process::exit(1)
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!(
            "Pulse Guard {} ({})",
            env!("CARGO_PKG_VERSION"),
            if !cfg!(target_os = "macos") {
                "public beta"
            } else {
                "desktop preview"
            }
        );
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        #[cfg(not(target_os = "macos"))]
        println!("Usage: pulse-guard [--background | --snapshot | --version | --help]\nRun without arguments to open the desktop dashboard.");
        #[cfg(target_os = "macos")]
        println!("Usage: pulse-guard [--snapshot | --version | --help]\nRun without arguments for the local CPU and memory dashboard.");
        return;
    }
    if args.len() == 1 && args[0] == "--snapshot" {
        return snapshot(platform::Sampler::new());
    }
    #[cfg(target_os = "linux")]
    if args.is_empty() || args.len() == 1 && args[0] == "--background" {
        return platform::desktop();
    }
    #[cfg(not(target_os = "linux"))]
    if args.is_empty()
        || (cfg!(target_os = "windows") && args.len() == 1 && args[0] == "--background")
    {
        if let Err(e) = dashboard::browser::run(platform::Sampler::new()) {
            #[cfg(target_os = "windows")]
            platform::tray::error(&e.to_string());
            eprintln!("Dashboard failed. {e}");
            std::process::exit(1)
        }
        return;
    }
    eprintln!("Run pulse-guard --help for supported options.");
    std::process::exit(2)
}
