mod end_task;
mod engine;
mod guard;
mod hardware;
mod relief;
mod settings;
mod startup;
mod thermal;
mod ui;
mod updates;
use std::{thread, time::Duration};
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("Pulse Guard {} (public beta)", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Usage: pulse-guard [--background | --snapshot | --version | --help]\nRun without arguments to open the desktop dashboard.");
        return;
    }
    if args.len() > 1
        || args
            .iter()
            .any(|a| a != "--background" && a != "--snapshot")
    {
        eprintln!("Run pulse-guard --help for supported options.");
        std::process::exit(2)
    }
    if args.iter().any(|a| a == "--snapshot") {
        let mut sampler = engine::Sampler::new();
        sampler.sample();
        thread::sleep(Duration::from_secs(1));
        let f = sampler.sample();
        println!(
            "CPU {}   Memory {}   Disk {}   Network {}\n{}\n{} processes",
            engine::pct(f.values[0]),
            engine::pct(f.values[1]),
            engine::rate(f.values[2]),
            engine::rate(f.values[3]),
            f.devices,
            f.tasks.len()
        );
    } else {
        // Avoid loading the dedicated graphics stack for simple 2D charts.
        if std::env::var_os("GSK_RENDERER").is_none() {
            std::env::set_var("GSK_RENDERER", "cairo");
            if std::env::var_os("GDK_DEBUG").is_none() {
                std::env::set_var("GDK_DEBUG", "gl-disable,vulkan-disable");
            }
        }
        ui::run()
    }
}
