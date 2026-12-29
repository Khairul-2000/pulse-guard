mod collector;
mod config;
mod end_task;
mod hardware;
mod notifications;
mod relief;
mod startup;
mod ui;
mod updates;
pub use collector::Sampler;
pub fn desktop() {
    // Avoid loading the dedicated graphics stack for simple 2D charts.
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
        if std::env::var_os("GDK_DEBUG").is_none() {
            std::env::set_var("GDK_DEBUG", "gl-disable,vulkan-disable");
        }
    }
    ui::run()
}
