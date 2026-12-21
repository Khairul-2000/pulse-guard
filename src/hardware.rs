#[derive(Default, Clone)]
pub struct Sensors {
    pub gpu: String,
    pub load: Option<f64>,
    pub vram: Option<f64>,
    pub capacity: Option<f64>,
    pub temperature: String,
    pub watts: String,
    pub cpu: String,
    pub drive: String,
    pub disk_temp: String,
    pub root: String,
    pub free: String,
}
fn number(s: &str) -> Option<f64> {
    s.split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
}
use crate::engine::{names, read};
use std::{fs, process::Command};
fn query(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "1", "2", cmd])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(match out.status.code() {
            Some(124) => "query timed out".into(),
            Some(127) => format!("{cmd} missing"),
            _ => "query failed, check driver and permissions".into(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
fn nvidia(id: &str, data: &mut Sensors) -> String {
    match query(
        "/usr/bin/nvidia-smi",
        &[
            "-i",
            id,
            "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw",
            "--format=csv,noheader",
        ],
    ) {
        Ok(s) => {
            let f: Vec<_> = s.split(", ").collect();
            if f.len() == 6 {
                if data.gpu.is_empty() {
                    data.gpu = f[0].into();
                    data.load = number(f[1]);
                    data.vram = number(f[2]).map(|n| n * 1048576.);
                    data.capacity = number(f[3]).map(|n| n * 1048576.);
                    data.temperature = number(f[4])
                        .map(|v| format!("{v:.1} °C"))
                        .unwrap_or_default();
                    data.watts = f[5].into();
                }
                return format!(
                    "{}     {} load     {} / {} VRAM     {} °C     {}  ·  nvidia-smi",
                    f[0], f[1], f[2], f[3], f[4], f[5]
                );
            }
            "Unexpected nvidia-smi result".into()
        }
        Err(e) => format!("NVIDIA • {e} (nvidia-smi)"),
    }
}
fn graphics(data: &mut Sensors) -> String {
    let mut s = String::from("\nGRAPHICS     PCI devices\n");
    let mut list = vec![];
    for id in names("/sys/bus/pci/devices") {
        let p = format!("/sys/bus/pci/devices/{id}");
        if !read(format!("{p}/class")).starts_with("0x03") {
            continue;
        }
        list.push((
            id,
            p.clone(),
            read(format!("{p}/vendor")),
            read(format!("{p}/power/runtime_status")),
        ));
    }
    let nv_safe = list
        .iter()
        .all(|(_, _, v, state)| v != "0x10de" || state == "active");
    for (id, p, v, state) in list {
        let driver = fs::read_link(format!("{p}/driver"))
            .ok()
            .and_then(|x| Some(x.file_name()?.to_string_lossy().into_owned()))
            .unwrap_or("no driver".into());
        let vendor = match v.as_str() {
            "0x10de" => "NVIDIA",
            "0x8086" => "Intel",
            "0x1002" => "AMD",
            _ => &v,
        };
        s += &format!("{vendor}   {id}   ·   {driver}   ·   {state}\n");
        if state == "suspended" || state == "suspending" {
            s += "Sleeping • polling skipped\n";
            continue;
        }
        let line = match vendor {
            "NVIDIA" if nv_safe => nvidia(&id, data),
            "NVIDIA" => "Polling paused • check NVIDIA runtime power state".into(),
            "Intel" => {
                let mhz = names(&format!("{p}/drm")).into_iter().find_map(|d| {
                    read(format!("{p}/drm/{d}/gt/gt0/rps_act_freq_mhz"))
                        .parse::<u32>()
                        .ok()
                });
                format!(
                    "{}   ·   utilization unavailable from this collector",
                    mhz.map_or("Clock unavailable".into(), |m| format!("{m} MHz"))
                )
            }
            "AMD" => read(format!("{p}/gpu_busy_percent")).parse::<u32>().map_or(
                "Utilization unavailable".into(),
                |x| {
                    if data.gpu.is_empty() {
                        data.gpu = format!("AMD {id}");
                        data.load = Some(x as f64);
                    }
                    format!("{x}% load")
                },
            ),
            _ => "No telemetry provider".into(),
        };
        s += &format!("{line}\n");
    }
    s
}
pub fn report() -> (String, Sensors) {
    let mut data = Sensors::default();
    let mut s = graphics(&mut data);
    s += "\nTEMPERATURES     hwmon\n";
    for d in names("/sys/class/hwmon") {
        let p = format!("/sys/class/hwmon/{d}");
        let chip = read(format!("{p}/name"));
        if matches!(
            chip.as_str(),
            "amdgpu" | "nouveau" | "nvidia" | "i915" | "xe"
        ) {
            continue;
        }
        let model = read(format!("{p}/device/model"));
        let mut values = vec![];
        for f in names(&p) {
            if !f.starts_with("temp") || !f.ends_with("_input") {
                continue;
            }
            if let Ok(n) = read(format!("{p}/{f}")).parse::<i32>() {
                let key = f.trim_end_matches("_input");
                let label = read(format!("{p}/{key}_label"));
                let name = match (chip.as_str(), label.as_str()) {
                    ("coretemp", "Package id 0") | ("k10temp", "Tctl") => Some("CPU"),
                    ("nvme", "Composite") => Some("NVMe"),
                    _ => None,
                };
                if let Some(title) = name {
                    let temp = format!("{:.1} °C", n as f64 / 1000.);
                    if title == "CPU" {
                        data.cpu = temp
                    } else if data.drive.is_empty() {
                        data.disk_temp = temp;
                        data.drive = model.clone();
                    }
                }
                values.push(format!(
                    "{}  {:.1} °C",
                    if label.is_empty() { key } else { &label },
                    n as f64 / 1000.
                ));
            }
        }
        if !values.is_empty() {
            s += &format!("{chip} {model}    {}\n", values.join("    "));
        }
    }
    s += "\nFILESYSTEM     Root volume\n";
    s += &query(
        "/usr/bin/df",
        &["-h", "--output=source,size,used,avail,pcent", "/"],
    )
    .unwrap_or_else(|e| e);
    if let Some(l) = s.lines().last() {
        let f: Vec<_> = l.split_whitespace().collect();
        if f.len() == 5 && f[4].ends_with('%') {
            data.root = f[4].into();
            data.free = f[3].into();
        }
    }
    (s, data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_gpu_values_stay_missing() {
        for text in ["", "N/A", "[Not Supported]", "NaN", "-1 W", "inf"] {
            assert_eq!(number(text), None);
        }
        assert_eq!(number("0 %"), Some(0.0));
        assert_eq!(number("23.5 W"), Some(23.5));
    }
}
