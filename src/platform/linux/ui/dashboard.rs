use super::*;
use pulse_guard_core::guard::{level, Guard};
pub(super) struct Dashboard {
    pub panel: P,
    pub alert: P,
    pub test: P,
    pub review: P,
    pub ring: P,
    heading: P,
    reason: P,
    trend: P,
    values: [P; 4],
    badges: [P; 4],
    advice: P,
    process: P,
    events: [P; 3],
    pub guard: Guard,
}
unsafe fn line(b: P, style: &str) -> P {
    let l = label(b, "", style);
    gtk_label_set_ellipsize(l, 3);
    gtk_widget_set_hexpand(l, 1);
    l
}
impl Dashboard {
    pub unsafe fn build(parent: P) -> Self {
        let panel = row(parent, 1, 15);
        class(panel, "main");
        gtk_widget_set_hexpand(panel, 1);
        let bar = row(panel, 0, 10);
        let title = label(bar, "System health", "titlebig");
        gtk_widget_set_hexpand(title, 1);
        let test = button(bar, "Test alert");
        class(test, "quiet");
        let alert = button(bar, "Alerts on");
        class(alert, "switch");
        let hero = row(panel, 0, 24);
        class(hero, "hero");
        let ring = gtk_drawing_area_new();
        gtk_widget_set_size_request(ring, 126, 126);
        gtk_box_append(hero, ring);
        let info = row(hero, 1, 7);
        label(info, "SYSTEM RISK", "kicker");
        let heading = line(info, "headline");
        let reason = line(info, "sub");
        let trend = line(info, "small");
        let cards = row(panel, 0, 11);
        gtk_box_set_homogeneous(cards, 1);
        let mut values = [nil(); 4];
        let mut badges = values;
        for (k, s) in ["Memory", "CPU", "Storage", "GPU"].iter().enumerate() {
            let card = row(cards, 1, 7);
            class(card, "fact");
            label(card, s, "small");
            values[k] = line(card, "number");
            badges[k] = line(card, "badge");
        }
        let action = row(panel, 0, 12);
        class(action, "suggest");
        let copy = row(action, 1, 7);
        label(copy, "RECOMMENDATION", "kicker");
        let advice = label(copy, "", "suggestion");
        gtk_label_set_wrap(advice, 1);
        gtk_widget_set_hexpand(advice, 1);
        let process = line(copy, "small");
        let review = button(action, "Review");
        class(review, "primary");
        gtk_widget_set_valign(review, 3);
        let log = row(panel, 1, 10);
        class(log, "activity");
        gtk_widget_set_vexpand(log, 1);
        label(log, "Recent activity", "resource");
        let events = std::array::from_fn(|_| line(log, "logline"));
        label(panel,"10 s pressure averages    •    Local analysis only    •    No automatic process actions","small");
        Self {
            panel,
            alert,
            test,
            review,
            ring,
            heading,
            reason,
            trend,
            values,
            badges,
            advice,
            process,
            events,
            guard: Guard::default(),
        }
    }
    pub unsafe fn refresh(&self) {
        let g = &self.guard;
        set(
            self.heading,
            if let Some((level, _)) = &g.heat.current {
                if *level == 2 {
                    "Critical temperature"
                } else {
                    "High temperature"
                }
            } else if g.missing && g.score < 30 {
                "Limited readings"
            } else {
                match g.score {
                    0..=29 => "Running smoothly",
                    30..=49 => "Elevated demand",
                    50..=69 => "Watch resource usage",
                    70..=89 => "High slowdown risk",
                    _ => "Critical pressure",
                }
            },
        );
        if g.muted {
            class(self.alert, "muted")
        } else {
            gtk_widget_remove_css_class(self.alert, c("muted").as_ptr())
        }
        set(self.reason, &g.reason);
        set(self.trend, &g.trend_text);
        set(self.advice, &g.advice);
        set(self.process, &g.process);
        for k in 0..4 {
            set(self.values[k], &g.readings[k]);
            let n = g.scores[k];
            let missing = g.readings[k].starts_with('—');
            set(
                self.badges[k],
                if missing { "Unavailable" } else { level(n) },
            );
            for (name, yes) in [
                ("ok", !missing && n < 30),
                ("warn", !missing && (30..70).contains(&n)),
                ("danger", !missing && n >= 70),
            ] {
                if yes {
                    class(self.badges[k], name)
                } else {
                    gtk_widget_remove_css_class(self.badges[k], c(name).as_ptr())
                }
            }
        }
        for (i, &w) in self.events.iter().enumerate() {
            set(w, g.events.get(i).map_or("", String::as_str))
        }
        gtk_button_set_label(
            self.alert,
            c(if g.muted {
                "Alerts off"
            } else if g.quiet {
                "Critical only"
            } else {
                "Alerts on"
            })
            .as_ptr(),
        );
        gtk_button_set_label(
            self.test,
            c(if g.alert_failed {
                "Alert unavailable"
            } else {
                "Test alert"
            })
            .as_ptr(),
        );
        gtk_widget_queue_draw(self.ring);
    }
}
pub(super) unsafe extern "C" fn gauge(_: P, cr: P, width: i32, height: i32, data: P) {
    let u = &*(data as *const Ui);
    let n = u.dash.guard.score;
    let x = width as f64 / 2.;
    let y = height as f64 / 2.;
    let (r, g, b) = match n {
        0..=29 => (0.31, 0.90, 0.72),
        30..=69 => (1., 0.73, 0.30),
        _ => (1., 0.42, 0.43),
    };
    let a = std::f64::consts::PI * 0.75;
    for i in 0..50 {
        let t = a + i as f64 * std::f64::consts::PI * 1.5 / 50.;
        cairo_set_source_rgba(cr, r, g, b, if i * 2 < n { 1. } else { 0.18 });
        cairo_set_line_width(cr, 10.);
        cairo_arc(cr, x, y, 54., t, t + 0.065);
        cairo_stroke(cr);
    }
    cairo_set_source_rgba(cr, 0.97, 0.99, 1., 1.);
    cairo_set_font_size(cr, 36.);
    cairo_move_to(cr, x - 11.5 * n.to_string().len() as f64, y + 9.);
    cairo_show_text(cr, c(&n.to_string()).as_ptr());
    cairo_set_font_size(cr, 12.);
    cairo_move_to(cr, x - 16., y + 30.);
    cairo_show_text(cr, c("/ 100").as_ptr());
}
