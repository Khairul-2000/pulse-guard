use super::*;
use crate::platform::{
    relief::{list, Window},
    updates::{Updates, VERSION},
};
pub(super) struct Controls {
    pub updates: Updates,
    pub panel: P,
    pub windows: P,
    auto: P,
    check: P,
    install: P,
    notes: P,
    status: P,
    refresh: P,
    rows: [P; 5],
    desc: [P; 5],
    message: P,
    choices: Vec<Window>,
    pending: Option<usize>,
    cancel: P,
    confirm: P,
}
unsafe fn paragraph(b: P, s: &str) -> P {
    let l = label(b, s, "sub");
    gtk_label_set_wrap(l, 1);
    gtk_widget_set_hexpand(l, 1);
    l
}
impl Controls {
    pub unsafe fn build(parent: P, updates: Updates) -> Self {
        let panel = row(parent, 1, 18);
        class(panel, "main");
        gtk_widget_set_hexpand(panel, 1);
        gtk_widget_set_visible(panel, 0);
        label(panel, "Software updates", "titlebig");
        let hero = row(panel, 1, 14);
        class(hero, "hero");
        label(hero, &format!("Pulse Guard    /    v{VERSION}"), "headline");
        let status = paragraph(hero, "");
        let actions = row(hero, 0, 10);
        let check = button(actions, "Check now");
        class(check, "quiet");
        let notes = button(actions, "Release notes");
        class(notes, "quiet");
        let install = button(actions, "Install update");
        class(install, "primary");
        let settings = row(panel, 1, 12);
        class(settings, "activity");
        let bar = row(settings, 0, 8);
        let heading = label(bar, "Automatic checks", "resource");
        gtk_widget_set_hexpand(heading, 1);
        let auto = button(bar, "Off");
        class(auto, "switch");
        paragraph(settings,"Check daily for new betas and retry after API limits reset. The release feed works without API quota. No hardware or process readings are sent.");
        let help = row(panel, 1, 12);
        class(help, "activity");
        label(help, "Before installing", "resource");
        paragraph(help,"The installer comes from Khairul-2000/pulse-guard on GitHub. Pulse Guard checks the package against the API digest or published SHA-256 checksum. Beta packages are unsigned. Ubuntu asks for authorization before changing your system.");
        paragraph(help,"Installing is optional. Restarting Pulse Guard clears recent graphs and alert history.");
        let windows = row(parent, 1, 14);
        class(windows, "main");
        gtk_widget_set_hexpand(windows, 1);
        gtk_widget_set_visible(windows, 0);
        let bar = row(windows, 0, 10);
        let title = label(bar, "Memory relief", "titlebig");
        gtk_widget_set_hexpand(title, 1);
        let refresh = button(bar, "Refresh");
        class(refresh, "quiet");
        paragraph(windows,"Choose a window to review. Memory is for its owner process and may be shared by multiple windows. Closing a browser window can close several tabs.");
        let mut desc = [nil(); 5];
        let rows = std::array::from_fn(|i| {
            let b = button(windows, "");
            class(b, "quiet");
            let l = gtk_label_new(nil());
            gtk_label_set_xalign(l, 0.);
            gtk_label_set_ellipsize(l, 3);
            gtk_widget_set_hexpand(l, 1);
            gtk_button_set_child(b, l);
            desc[i] = l;
            b
        });
        let decision = row(windows, 1, 12);
        class(decision, "activity");
        let message = paragraph(decision, "");
        let buttons = row(decision, 0, 10);
        let cancel = button(buttons, "Cancel");
        class(cancel, "quiet");
        let confirm = button(buttons, "Request close");
        class(confirm, "primary");
        let obj = Self {
            updates,
            panel,
            windows,
            auto,
            check,
            install,
            notes,
            status,
            refresh,
            rows,
            desc,
            message,
            choices: vec![],
            pending: None,
            cancel,
            confirm,
        };
        obj.render();
        obj
    }
    pub unsafe fn connect_all(&self, data: P) {
        for w in self.rows.into_iter().chain([
            self.auto,
            self.check,
            self.install,
            self.notes,
            self.refresh,
            self.cancel,
            self.confirm,
        ]) {
            connect(w, "clicked", action as P, data)
        }
    }
    pub unsafe fn render(&self) {
        let s = &self.updates;
        set(self.status, &s.display());
        gtk_button_set_label(
            self.auto,
            c(if s.auto {
                "Daily  ·  On"
            } else {
                "Daily  ·  Off"
            })
            .as_ptr(),
        );
        active(self.auto, s.auto);
        gtk_widget_set_sensitive(self.check, (!s.busy() && !s.restart) as i32);
        gtk_widget_set_visible(self.install, (!s.busy() && s.offer.is_some()) as i32);
        if let Some(r) = &s.offer {
            gtk_button_set_label(
                self.install,
                c(&if s.restart {
                    "Restart now".into()
                } else {
                    format!("Install v{}", r.name)
                })
                .as_ptr(),
            );
        }
    }
    pub unsafe fn refresh_windows(&mut self, tasks: &[Task]) {
        self.pending = None;
        self.choices.clear();
        match list(tasks) {
            Ok(v) => {
                self.choices = v;
                set(
                    self.message,
                    if self.choices.is_empty() {
                        "No eligible windows found."
                    } else {
                        "Showing up to five windows. Nothing closes until you confirm."
                    },
                )
            }
            Err(e) => set(self.message, e),
        }
        for (i, &b) in self.rows.iter().enumerate() {
            gtk_widget_set_visible(b, (i < self.choices.len()) as i32);
            active(b, false);
            if let Some(w) = self.choices.get(i) {
                set(
                    self.desc[i],
                    &format!(
                        "{}    ·    {}    ·    {}",
                        size(Some(w.rss)),
                        w.name,
                        w.title
                    ),
                );
            }
        }
        self.prompt(false)
    }
    unsafe fn prompt(&self, on: bool) {
        gtk_widget_set_visible(self.confirm, on as i32);
        gtk_widget_set_visible(self.cancel, on as i32)
    }
    pub unsafe fn clicked(&mut self, w: P, tasks: &[Task]) -> bool {
        if w == self.auto {
            self.updates.toggle()
        } else if w == self.check {
            self.updates.check(false)
        } else if w == self.notes {
            let target = self
                .updates
                .offer
                .as_ref()
                .map(|r| format!("/tag/v{}", r.name))
                .unwrap_or_default();
            thread::spawn(move || {
                let _ = std::process::Command::new("/usr/bin/xdg-open")
                    .arg(format!(
                        "https://github.com/Khairul-2000/pulse-guard/releases{target}"
                    ))
                    .status();
            });
        } else if w == self.install {
            if self.updates.restart {
                use std::os::unix::process::CommandExt;
                let err = std::process::Command::new("/usr/bin/pulse-guard").exec();
                self.updates.status = format!("Restart manually. {err}");
            } else {
                self.updates.upgrade()
            }
        } else if w == self.refresh || w == self.cancel {
            self.refresh_windows(tasks)
        } else if let Some(i) = self.rows.iter().position(|b| *b == w) {
            if let Some(win) = self.choices.get(i) {
                self.pending = Some(i);
                for (j, b) in self.rows.iter().enumerate() {
                    active(*b, i == j)
                }
                set(self.message,&format!("Save your work first. Ask {} (PID {}) to close “{}”? The app may exit without prompting.",win.name,win.pid,win.title.chars().take(100).collect::<String>()));
                self.prompt(true)
            }
        } else if w == self.confirm {
            if let Some(win) = self.pending.take().and_then(|i| self.choices.get(i)) {
                let result = win.request_close(tasks);
                self.refresh_windows(tasks);
                set(
                    self.message,
                    match result {
                        Ok(()) => "Close requested. Check the app for a save prompt, then refresh.",
                        Err(e) => e,
                    },
                );
            }
        } else {
            return false;
        }
        self.render();
        true
    }
}
