# Pulse Guard 0.9 architecture

## Platform status

| Component | Ubuntu | Windows | macOS |
|---|---|---|---|
| CPU and memory snapshot | Yes | Beta | Preview |
| Live dashboard | GTK4 with WebKitGTK 6 | Local browser | Local browser preview |
| Desktop alerts | Yes | CPU and memory | Planned |
| Tray and startup | Yes | Yes | Planned |
| Process actions and updates | Linux integration | Read-only processes, manual upgrades | Planned |
| GPU, temperature, disk and network | Driver dependent | Performance counters, no temperatures | Planned |
| Installer | amd64 Debian package | Per-user x64 NSIS | Planned |

The preview binaries support `--snapshot`, `--help` and `--version`. Running without arguments opens the dashboard. Linux and Windows support background mode.

## Display readings

`src/dashboard/index.html` contains the shared page, styles and chart renderer. Rust converts readings to JSON in `src/dashboard/mod.rs`. Missing measurements remain null. The page needs no external assets.

On Ubuntu, WebKitGTK displays the embedded page without a server. The Linux bridge sends readings to the page and accepts navigation requests. End task requests include the process ID and start time. GTK presents the confirmation and the Linux action handler rechecks the process. The Linux app resolves its WebKitGTK 6 functions on first use after checking session compatibility. The package still depends on WebKitGTK. Closing to the tray releases the web view and native window surface. GTK recreates the surface on presentation. The library handle stays open because registered GTK types reference its code. If the session blocks user namespace mapping, Pulse Guard uses its existing GTK interface to keep WebKit isolation intact.

Windows and macOS run a read-only loopback server on a temporary port. The default browser opens a random session URL. Only the dashboard and latest sample are served. Keep the URL private. The Mac preview stops after two minutes without requests. Windows keeps the tray running until Quit. It switches to two-second samples without per-process enumeration six seconds after dashboard polling stops.

## Collect readings

The application selects one adapter at compile time in `src/main.rs`. The GTK linker configuration uses Cargo's target OS. A Windows or macOS build excludes the Linux desktop, package installer, Unix process signals and desktop configuration writes.

Implement `pulse_guard_core::Collector` in a target module. The sampler owns its counters. The UI receives owned frames and never calls sensor APIs directly. The Linux worker uses `Mode::Background` for slower sampling. One-shot previews take a baseline and a second reading roughly one second later.

- Linux keeps procfs, sysfs, PSI, hwmon and driver queries in `src/platform/linux`.
- Windows uses [GetSystemTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes) and [GlobalMemoryStatusEx](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-globalmemorystatusex). CPU totals include idle ticks. Machines with multiple processor groups need further validation. Tool Help supplies process names. CPU and I/O deltas use PID plus creation time, and memory is the working set. The Windows adapter queries disk, network and GPU activity via [performance counter arrays](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhgetformattedcounterarrayw). Missing providers leave readings unavailable. The Windows [notification area icon](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-notifyicondataw) owns the open and quit actions. CPU at or above 95% for ten seconds can trigger an alert. The memory trend and cooldown use the shared engine.
- macOS uses [Mach host statistics](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/host_info.h) and physical memory from sysctl. Available memory is estimated from free plus inactive pages. The [VM counters](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/vm_statistics.h) already include speculative pages in the free count. Validate this approximation before enabling memory forecasts on macOS.

## Shared data and decisions

`src/core` builds as a library with unsafe Rust forbidden. All adapters use the same frame. Rates use bytes per second, capacities use bytes, temperatures use Celsius, and CPU values are percentages of machine time. Unknown readings are `None`. The CPU baseline is discarded after a sampling gap or counter reset. Keep unavailable process lists out of process counts in previews.

`Guard::update` evaluates the frame, updates risk and history text, and returns alerts with a destination and urgency. It cannot open a window, signal a process or send a notification. Linux maps destinations to existing views and sends alerts through its own notification service. Evaluate the frame before adding it to rolling history, which compacts older process lists. Do not substitute native resource usage for Linux PSI.

Settings parsing, thresholds, quiet mode, cooldowns and heat episodes live in the core. The Ubuntu adapter owns the XDG path, atomic file replacement and sampling interval. The existing settings-v1 format, update preferences, startup entry and application ID are retained. New ports should choose native storage and validate platform-specific process naming before enabling application rules.

## Validate a port

Use Rust 1.75 or later and a native linker on the target host.

```sh
cargo test --locked --offline --lib
cargo test --locked --offline
cargo run --locked --offline -- --snapshot
```

The library tests can run without GTK. The full suite exercises the actual preview executable on each host. The native preview workflow runs on Windows and macOS for pull requests, pushes to main and manual runs. Ubuntu has its own packaging workflow. Cross-target checks cannot validate final linking, API availability or actual readings. Before shipping desktop builds, compare snapshots against local monitors on idle and busy machines, check resume and missing sensors, then add native UI and notification tests.
