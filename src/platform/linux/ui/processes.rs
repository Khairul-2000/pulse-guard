use super::*;
use crate::platform::end_task;
pub const COUNT: usize = 25;
pub struct Processes {
    pub rows: [P; COUNT],
    cells: [[P; 5]; COUNT],
    items: [Option<Task>; COUNT],
    pub panel: P,
    pub bar: P,
    pub relief: P,
    pub end: P,
    pub confirm: P,
    pub cancel: P,
    info: P,
    selected: Option<Task>,
    pending: bool,
    result: String,
}
unsafe fn columns(parent: P) -> [P; 5] {
    std::array::from_fn(|i| {
        let l = label(parent, "", "cell");
        gtk_label_set_ellipsize(l, 3);
        gtk_widget_set_size_request(l, [150, 80, 90, 110, 125][i], -1);
        gtk_widget_set_hexpand(l, (i == 0) as i32);
        gtk_label_set_xalign(l, if i == 0 { 0. } else { 1. });
        l
    })
}
impl Processes {
    pub unsafe fn build(table: P, relief: P) -> Self {
        label(relief, "Memory relief", "titlebig");
        label(relief,"Largest processes first. Memory can be shared across processes. Close unused apps normally when possible.","small");
        let bar = row(table, 0, 10);
        let info = label(bar, "", "model");
        gtk_label_set_wrap(info, 1);
        gtk_widget_set_hexpand(info, 1);
        let confirm = button(bar, "Confirm end");
        class(confirm, "endtask");
        let cancel = button(bar, "Cancel");
        gtk_widget_set_size_request(cancel, 100, -1);
        let end = button(bar, "End task");
        class(end, "endtask");
        let panel = row(table, 1, 0);
        class(panel, "panel");
        let head = row(panel, 0, 10);
        class(head, "procHead");
        for (l, s) in columns(head)
            .into_iter()
            .zip(["PROCESS", "PID", "CPU", "MEMORY", "DISK I/O"])
        {
            set(l, s)
        }
        let scroll = gtk_scrolled_window_new();
        gtk_widget_set_vexpand(scroll, 1);
        gtk_box_append(panel, scroll);
        let list = gtk_box_new(1, 0);
        gtk_scrolled_window_set_child(scroll, list);
        let mut cells = [[nil(); 5]; COUNT];
        let rows = std::array::from_fn(|i| {
            let b = button(list, "");
            class(b, "procRow");
            let line = gtk_box_new(0, 10);
            gtk_button_set_child(b, line);
            cells[i] = columns(line);
            b
        });
        Self {
            panel,
            bar,
            relief,
            info,
            cancel,
            end,
            confirm,
            rows,
            cells,
            items: std::array::from_fn(|_| None),
            pending: false,
            selected: None,
            result: String::new(),
        }
    }
    // GtkSearchEntry emits a delayed change after the dashboard fills the PID.
    pub fn reviewing(&self, query: &[u8]) -> bool {
        self.pending
            && self
                .selected
                .as_ref()
                .is_some_and(|p| p.pid.to_string().as_bytes() == query)
    }
    pub fn review(&mut self, task: Task) {
        self.clear();
        self.selected = Some(task);
        self.pending = true;
    }
    pub fn clear(&mut self) {
        self.selected = None;
        self.pending = false;
        self.result.clear()
    }
    pub fn click(&mut self, w: P, live: bool) -> bool {
        if let Some(i) = self.rows.iter().position(|b| *b == w) {
            self.clear();
            if live {
                self.selected = self.items[i].clone()
            }
        } else if w == self.cancel {
            self.clear()
        } else if w == self.end || w == self.confirm {
            if let Some(p) = &self.selected {
                if !live {
                    self.clear();
                    return true;
                }
                if !self.pending && w == self.end {
                    self.pending = true
                } else if self.pending && w == self.confirm {
                    self.result=match end_task::terminate(p){Ok(())=>format!("End request sent to {} (PID {}). It may take time or ignore the request.",p.name,p.pid),Err(e)=>e.into()};
                    self.selected = None;
                    self.pending = false
                }
            }
        } else {
            return false;
        }
        true
    }
    pub unsafe fn update(&mut self, page: &[&Task], last: &Frame, past: bool) {
        let live = !past && last.at.elapsed().as_secs() <= 5;
        let present = |p: &Task| {
            last.tasks
                .iter()
                .any(|t| t.pid == p.pid && t.start == p.start && t.name == p.name)
        };
        if self.selected.as_ref().is_some_and(|p| !live || !present(p)) {
            self.clear();
            self.result = "Selection expired. Select a live process.".into()
        }
        for i in 0..COUNT {
            let b = self.rows[i];
            let item = page.get(i).copied();
            self.items[i] = item.cloned();
            gtk_widget_set_visible(b, item.is_some() as i32);
            if let Some(p) = item {
                let selected = self
                    .selected
                    .as_ref()
                    .is_some_and(|v| v.pid == p.pid && v.start == p.start);
                active(b, selected);
                let name = if past && !present(p) {
                    format!("{} (gone)", p.name)
                } else {
                    p.name.clone()
                };
                for (l, text) in self.cells[i].into_iter().zip([
                    name,
                    p.pid.to_string(),
                    pct(p.values[0]),
                    size(p.values[1]),
                    rate(p.values[2]),
                ]) {
                    set(l, &text)
                }
            }
        }
        let mut allowed = false;
        let msg = if !live {
            "Return to live readings to end a task.".into()
        } else if let Some(p) = &self.selected {
            let id = format!("{}  ·  PID {}", p.name, p.pid);
            match end_task::eligible(p) {
                Err(e) => format!("{id}   ·   {e}"),
                Ok(()) => {
                    allowed = true;
                    if self.pending {
                        format!("End {id}? Unsaved work may be lost.")
                    } else {
                        id
                    }
                }
            }
        } else if !self.result.is_empty() {
            self.result.clone()
        } else {
            "Select a process to review it.".into()
        };
        set(self.info, &msg);
        gtk_widget_set_visible(self.cancel, self.selected.is_some() as i32);
        gtk_widget_set_sensitive(self.end, allowed as i32);
        gtk_widget_set_visible(self.end, (!self.pending) as i32);
        gtk_widget_set_visible(self.confirm, self.pending as i32);
        gtk_widget_set_sensitive(self.confirm, allowed as i32);
    }
}
