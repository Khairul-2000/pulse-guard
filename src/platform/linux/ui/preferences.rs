use super::*;
use pulse_guard_core::settings::{Rule, Settings, METRICS, UNITS};
extern "C" {
    fn gtk_spin_button_new_with_range(min: f64, max: f64, step: f64) -> P;
    fn gtk_spin_button_set_value(w: P, v: f64);
    fn gtk_spin_button_get_value(w: P) -> f64;
    fn gtk_spin_button_update(w: P);
    fn gtk_check_button_new_with_label(s: Str) -> P;
    fn gtk_check_button_set_active(w: P, v: i32);
    fn gtk_check_button_get_active(w: P) -> i32;
    fn gtk_entry_new() -> P;
    fn gtk_entry_set_placeholder_text(w: P, s: Str);
}
unsafe fn check(parent: P, name: &str) -> P {
    let w = gtk_check_button_new_with_label(c(name).as_ptr());
    gtk_box_append(parent, w);
    w
}
unsafe fn spin(parent: P, max: f64, step: f64) -> P {
    let w = gtk_spin_button_new_with_range(1., max, step);
    gtk_box_append(parent, w);
    w
}
unsafe fn number(w: P) -> f64 {
    gtk_spin_button_update(w);
    gtk_spin_button_get_value(w)
}
unsafe fn entry(parent: P, title: &str, hint: &str) -> P {
    label(parent, title, "sub");
    let w = gtk_entry_new();
    gtk_entry_set_placeholder_text(w, c(hint).as_ptr());
    gtk_box_append(parent, w);
    w
}
unsafe fn section(parent: P, title: &str) -> P {
    let b = row(parent, 1, 10);
    class(b, "activity");
    label(b, title, "kicker");
    b
}
pub(super) struct Preferences {
    pub panel: P,
    pub startup: P,
    pub quit: P,
    pub apply: P,
    pub reset: P,
    status: P,
    rules: [[P; 4]; 5],
    quiet: P,
    heat: P,
    numbers: [P; 4],
    lists: [P; 3],
}
impl Preferences {
    pub unsafe fn build(parent: P, guard: &pulse_guard_core::guard::Guard) -> Self {
        let panel = row(parent, 1, 12);
        class(panel, "main");
        gtk_widget_set_hexpand(panel, 1);
        gtk_widget_set_visible(panel, 0);
        let header = row(panel, 0, 10);
        gtk_widget_set_hexpand(label(header, "Settings", "titlebig"), 1);
        let reset = button(header, "Restore defaults");
        class(reset, "quiet");
        let apply = button(header, "Apply changes");
        class(apply, "primary");
        let status = label(
            panel,
            if guard.invalid_settings {
                "Settings could not be read. Defaults are active."
            } else {
                "Changes apply immediately after saving and persist across logins."
            },
            "model",
        );
        gtk_label_set_wrap(status, 1);
        let scroll = gtk_scrolled_window_new();
        gtk_widget_set_vexpand(scroll, 1);
        gtk_box_append(panel, scroll);
        let body = gtk_box_new(1, 14);
        gtk_scrolled_window_set_child(scroll, body);
        let background = section(body, "BACKGROUND MONITORING");
        let actions = row(background, 0, 12);
        let hint = label(
            actions,
            "Start monitoring when you sign in. Changes here take effect immediately.",
            "small",
        );
        gtk_widget_set_hexpand(hint, 1);
        gtk_label_set_wrap(hint, 1);
        let startup = button(actions, "Start at login");
        class(startup, "quiet");
        let quit = button(actions, "Quit Pulse Guard");
        let thermal = section(body, "HARDWARE TEMPERATURE");
        let heat = check(
            thermal,
            "Warn about sustained heat and critical sensor readings",
        );
        let hint=label(thermal,"Check Hardware for sensor limits. Warnings need 10 seconds of heat. Driver critical limits trigger on the next reading, even in quiet mode.","small");
        gtk_label_set_wrap(hint, 1);
        let custom = section(body, "CUSTOM RULES");
        label(
            custom,
            "Enable a resource to get an extra alert when it stays at or above the limit.",
            "model",
        );
        let rules = std::array::from_fn(|i| {
            let line = row(custom, 0, 12);
            let on = check(line, METRICS[i]);
            gtk_widget_set_hexpand(on, 1);
            let limit = spin(line, if i < 3 { 100. } else { 120. }, 1.);
            gtk_widget_set_size_request(label(line, UNITS[i], "small"), 26, -1);
            label(line, "for", "small");
            let seconds = spin(line, 600., 1.);
            label(line, "sec", "small");
            let critical = check(line, "Critical");
            [on, limit, seconds, critical]
        });
        label(
            custom,
            "Missing sensors are skipped. GPU memory and temperatures use fresh hardware samples.",
            "small",
        );
        let modes = section(body, "QUIET MODE");
        let quiet = check(
            modes,
            "Do not disturb   ·   Allow only critical resource alerts",
        );
        let games = entry(
            modes,
            "Automatically quiet while these processes run",
            "Game process names, e.g. dota2, cs2",
        );
        let apps = section(body, "APPLICATION RULES");
        let limits = entry(
            apps,
            "Memory limits in GiB, grouped by process name",
            "chrome=6, firefox=4",
        );
        label(
            apps,
            "Combined resident memory can count shared pages more than once.",
            "small",
        );
        let duration = row(apps, 0, 10);
        label(duration, "Alert after", "model");
        let seconds = spin(duration, 600., 1.);
        label(duration, "seconds above the limit", "model");
        let excluded = entry(
            apps,
            "Exclude from app alerts and Guard suggestions",
            "e.g. code, blender",
        );
        label(
            apps,
            "Use exact names from Processes. System-wide warnings stay active.",
            "small",
        );
        let timing = section(body, "MONITORING");
        let mut numbers = [nil(); 4];
        for (i, (name, max, unit)) in [
            ("Notification cooldown per rule", 120., "min"),
            ("Memory forecast horizon", 10., "min"),
            ("Background sampling interval", 3.5, "sec"),
        ]
        .into_iter()
        .enumerate()
        {
            let line = row(timing, 0, 10);
            gtk_widget_set_hexpand(label(line, name, "sub"), 1);
            numbers[i] = spin(line, max, if i == 2 { 0.5 } else { 1. });
            gtk_widget_set_size_request(label(line, unit, "small"), 40, -1);
        }
        numbers[3] = seconds;
        let result = Self {
            panel,
            startup,
            quit,
            apply,
            reset,
            status,
            rules,
            quiet,
            heat,
            numbers,
            lists: [limits, excluded, games],
        };
        result.fill(&guard.settings);
        result
    }
    unsafe fn fill(&self, s: &Settings) {
        for ([on, limit, seconds, critical], r) in self.rules.into_iter().zip(s.rules) {
            gtk_check_button_set_active(on, r.enabled as i32);
            gtk_spin_button_set_value(limit, r.limit as f64);
            gtk_spin_button_set_value(seconds, r.seconds as f64);
            gtk_check_button_set_active(critical, r.critical as i32);
        }
        gtk_check_button_set_active(self.heat, s.heat as i32);
        gtk_check_button_set_active(self.quiet, s.quiet as i32);
        for (w, n) in self.numbers.into_iter().zip([
            s.cooldown as f64,
            s.horizon as f64,
            s.interval as f64 / 1000.,
            s.app_seconds as f64,
        ]) {
            gtk_spin_button_set_value(w, n)
        }
        for (w, v) in
            self.lists
                .into_iter()
                .zip([s.app_text(), s.excluded.join(", "), s.games.join(", ")])
        {
            gtk_editable_set_text(w, c(&v).as_ptr())
        }
    }
    unsafe fn read(&self) -> Result<Settings, String> {
        let [cool, horizon, interval, duration] = self.numbers.map(|w| number(w));
        let mut s = Settings {
            rules: self.rules.map(|[on, limit, seconds, critical]| Rule {
                enabled: gtk_check_button_get_active(on) != 0,
                limit: number(limit).round() as u64,
                seconds: number(seconds).round() as u64,
                critical: gtk_check_button_get_active(critical) != 0,
            }),
            cooldown: cool.round() as u64,
            horizon: horizon.round() as u64,
            interval: (interval * 1000.).round() as u64,
            app_seconds: duration.round() as u64,
            heat: gtk_check_button_get_active(self.heat) != 0,
            quiet: gtk_check_button_get_active(self.quiet) != 0,
            ..Settings::default()
        };
        let [apps, excluded, games] = self.lists.map(|w| {
            CStr::from_ptr(gtk_editable_get_text(w))
                .to_string_lossy()
                .into_owned()
        });
        s.lists(&apps, &excluded, &games)?;
        crate::platform::config::save(&s)?;
        Ok(s)
    }
    pub unsafe fn clicked(&self, w: P, g: &mut pulse_guard_core::guard::Guard) -> bool {
        if w == self.reset {
            self.fill(&Settings::default());
            set(
                self.status,
                "Defaults ready. Choose Apply changes to save them.",
            );
        } else if w == self.apply {
            match self.read() {
                Ok(settings) => {
                    crate::platform::config::apply(g, settings);
                    self.fill(&g.settings);
                    set(
                        self.status,
                        "Saved. Your settings are active in the window and in the background.",
                    )
                }
                Err(e) => set(self.status, &e),
            }
        } else {
            return false;
        }
        true
    }
}
