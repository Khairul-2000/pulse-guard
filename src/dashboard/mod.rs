//! The same self-contained page runs in GTK's WebKit view and the read-only
//! loopback preview. No network fonts, scripts, external assets or telemetry.
use pulse_guard_core::{
    engine::{Frame, Value},
    guard::Guard,
};
use std::fmt::Write;
pub const PAGE: &str = include_str!("index.html");

fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c)
            }
            '\x00'..='\x1f' | '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                write!(out, "\\u{:04x}", c as u32).unwrap()
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
fn array<T>(values: impl IntoIterator<Item = T>, encode: impl Fn(T) -> String) -> String {
    let mut s = String::from("[");
    for v in values {
        if s.len() > 1 {
            s.push(',')
        }
        s.push_str(&encode(v))
    }
    s.push(']');
    s
}
fn num(v: Value) -> String {
    v.filter(|n| n.is_finite())
        .map_or_else(|| "null".into(), |n| format!("{n:.2}"))
}
fn readings(f: &Frame) -> [Value; 5] {
    [
        f.values[0],
        f.values[1],
        f.charts[4][0],
        f.values[2],
        f.values[3],
    ]
}
#[cfg(target_os = "linux")]
pub fn restored_page(history: &pulse_guard_core::engine::History) -> String {
    // The latest frame arrives via receive(). Seed only graph numbers,
    // never process names, titles or a second copy of the full frames.
    let points = array(
        history.0.iter().take(history.0.len().saturating_sub(1)),
        |f| {
            format!(
                "{{t:{},v:{},aux:{},gap:{}}}",
                f.wall
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis(),
                array(readings(f), num),
                array([0, 1, 4, 2, 3], |i| num(f.charts[i][1])),
                f.gap
            )
        },
    );
    PAGE.replacen("/*history*/[]", &points, 1)
}
pub fn sample(f: &Frame, guard: &Guard, update: bool) -> String {
    let values = readings(f);
    let mut out = format!(
        r#"{{"platform":{},"version":{},"time":{},"gap":{},"values":{},"titles":{},"stats":{},"charts":{},"cores":{},"temps":{},"limits":{},"devices":{},"fresh":{},"update":{}"#,
        quoted(std::env::consts::OS),
        quoted(env!("CARGO_PKG_VERSION")),
        f.wall
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        f.gap,
        array(values, num),
        array(&f.titles, |s| quoted(s)),
        array(&f.stats, |row| array(row, |s| quoted(s))),
        array(f.charts, |row| array(row, num)),
        array(f.cores.iter().copied(), num),
        array(f.temperatures, num),
        array(f.limits, num),
        quoted(&f.devices),
        f.fresh_sensors,
        update
    );
    write!(&mut out,r#","guard":{{"score":{},"advice":{},"reason":{},"trend":{},"events":{},"hot":{},"muted":{},"quiet":{}}}"#,
 guard.score,quoted(&guard.advice),quoted(&guard.reason),quoted(&guard.trend_text),array(&guard.events,|s|quoted(s)),guard.heat.current.is_some(),guard.muted,guard.quiet).unwrap();
    out.push_str(",\"tasks\":");
    out.push_str(&array(&f.tasks, |p| {
        format!(
            "[{},{},{},{},{},{}]",
            p.pid,
            quoted(&p.start.to_string()),
            quoted(&p.name),
            num(p.values[0]),
            num(p.values[1]),
            num(p.values[2])
        )
    }));
    out.push_str(",\"probes\":");
    out.push_str(&array(&f.probes, |p| {
        format!(
            "[{},{},{},{}]",
            quoted(&p.label),
            num(Some(p.value)),
            num(Some(p.warning)),
            num(p.critical)
        )
    }));
    out.push('}');
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(target_os = "linux")]
    fn restore_graphs_only() {
        use pulse_guard_core::engine::History;
        let mut history = History::default();
        let mut frame = Frame::empty();
        frame.devices = "private device string".into();
        frame.values = [Some(1.), Some(2.), Some(3.), Some(4.)];
        frame.charts[4][0] = Some(5.);
        history.push(frame);
        assert!(restored_page(&history).contains("series=[]"));
        history.push(Frame::empty());
        let page = restored_page(&history);
        assert_eq!(page.matches("v:[1.00,2.00,5.00,3.00,4.00]").count(), 1);
        assert!(!page.contains("private device string"));
    }
    #[test]
    fn escape_payload() {
        assert_eq!(quoted("a\"\n</x>\\"), r#""a\"\u000a\u003c/x\u003e\\""#);
        assert_eq!(num(Some(f64::NAN)), "null");
        let data = sample(&Frame::empty(), &Guard::default(), false);
        assert!(data.contains("\"values\":[null,null,null,null,null]"));
    }
}
#[cfg(any(test, not(target_os = "linux")))]
pub mod browser;
