# Pulse Guard

**A desktop monitor for Ubuntu and Windows that warns about resource pressure and helps you investigate recent slowdowns.**

[Download v0.9.0 beta](https://github.com/Khairul-2000/pulse-guard/releases/tag/v0.9.0) · [Report a bug](https://github.com/Khairul-2000/pulse-guard/issues/new/choose) · [Contribute](CONTRIBUTING.md) · [Release notes](CHANGELOG.md)

Pulse Guard combines live resource graphs, five minutes of in-memory history and local desktop alerts. It uses short-term trends and, on Linux, kernel pressure measurements. It never closes a window automatically. Window review reads local X11 titles only when requested. No telemetry is uploaded.

![CPU history and logical processor graphs in Pulse Guard](docs/performance.png)

## Windows 0.9.0 beta

[Windows x64 installer](https://github.com/Khairul-2000/pulse-guard/releases/download/v0.9.0/pulse-guard_0.9.0_windows_x64_setup.exe) · [Portable ZIP](https://github.com/Khairul-2000/pulse-guard/releases/download/v0.9.0/pulse-guard_0.9.0_windows_x64_portable.zip) · [SHA-256 checksums](https://github.com/Khairul-2000/pulse-guard/releases/download/v0.9.0/SHA256SUMS-Windows.txt)

See the [Windows installation and testing guide](docs/windows.md) for the x64 installer, optional startup, background alerts and portable build. The beta is unsigned. The dashboard opens in your default browser. Windows process monitoring is read-only. GPU, disk and network readings depend on available counters.

## Ubuntu dashboard

Run `cargo run --locked --offline` to open the new live dashboard. Select a resource to explore its history, switch between 30 seconds, one minute and five minutes, or pause the display. On Ubuntu, the dashboard runs inside the desktop window. Settings, alerts, updates and task confirmation use GTK controls. Use **Dashboard** to return.

The macOS source preview opens in your default browser and shows CPU and estimated memory only. Use `--snapshot` for a one-time terminal report. See the [architecture and porting guide](docs/architecture.md).

## Install the published 0.9.0 beta on Ubuntu 24.04 LTS

This public beta targets **64-bit x86 Ubuntu desktop**. Download `pulse-guard_0.9.0_amd64.deb` and `SHA256SUMS` from the same [GitHub release](https://github.com/Khairul-2000/pulse-guard/releases/tag/v0.9.0). In the download directory, run

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.9.0_amd64.deb
pulse-guard
```

Continue only if the checksum reports OK. The checksum checks file integrity. The package is unsigned. Run the app as your regular user. Search for **Pulse Guard** in the app launcher or run `pulse-guard --snapshot` for a one-time terminal report.

**Upgrading from 0.4.x** — Quit the old monitor from the tray first. APT will replace the old pulse-monitor package. The compatibility link at `/usr/bin/pulse-monitor` keeps existing package-based startup entries working. If you used a standalone copy, disable its startup before switching and turn it on again in the new app. Remove any old personal launcher that you created.

**Upgrading from 0.5.0** — Quit the old tray app and install this package once. Future versions can be installed from **Updates**. To uninstall, disable Start at login, quit and run `sudo apt remove pulse-guard`.

**Upgrading from 0.6.x or 0.8.x** — Open **Updates → Check now**, install v0.9.0, approve the Ubuntu prompt and choose **Restart now**.

## Settings and custom rules

Choose **Settings** in the sidebar. Changes take effect when you select **Apply changes**. **Restore defaults** fills in the original values for review before saving. Settings are stored locally in `$XDG_CONFIG_HOME/pulse-guard/settings-v1` (normally under `~/.config`). If that file is unreadable, Pulse Guard uses defaults and displays a warning in Settings.

- Tick **Memory usage**, set **85%** and **30 sec**, then apply. A sustained reading at or above the limit generates one alert. CPU usage, dedicated GPU memory and CPU/GPU temperatures have their own limits, durations and critical flags. Missing readings reset the timer. Hardware rules wait for a fresh sensor sample.
- Custom alerts are off by default. They supplement the adaptive risk dial and appear in recent Guard activity. A rule must drop below its limit and complete its cooldown before it can alert again. Editing limits or app rules resets custom timers. No rule closes apps.
- Under **Application rules**, try `chrome=6, firefox=4` for resident memory limits in GiB. Use exact Linux process names from **Processes** (case-insensitive ASCII, up to 15 bytes). Shared pages may be counted multiple times. Different helper names are separate. Exclusions apply to app rules and Guard attribution. They leave system totals, pressure alerts and manual window review intact.
- **Do not disturb** keeps only critical resource warnings. List game process names to enable this automatically while any is running. **Alerts off** mutes even critical resource alerts. Test alerts and update notices are separate.
- Adjust the cooldown (1–120 minutes), memory forecast horizon (1–10 minutes) and hidden sampling interval (1–3.5 seconds). Hardware refresh has its own slower schedule.

## Hardware temperature

Automatic temperature warnings are on by default. Use **Settings → Hardware temperature** to change this. **Hardware → Thermal limits** lists readable channels and limits in °C. Pulse Guard reads Linux hwmon and supported active NVIDIA GPUs. Missing sensors cannot trigger alerts. Driver support varies, including on laptops with sleeping GPUs.

- A channel must stay at or above its warning limit across fresh samples spanning at least 10 seconds. Hidden mode refreshes hardware roughly every 20 seconds, so warnings can arrive later and brief spikes may be missed.
- The app uses reported maximum and critical limits between 30 and 150 °C. When a maximum is missing or invalid, the experimental warning defaults are 80 °C for graphics, 75 °C for NVMe and drivetemp, and 85 °C elsewhere. These are notification preferences, not ratings for your hardware.
- A reported critical threshold triggers on the first reading, including during quiet mode. The main **Alerts off** control mutes resource notifications. The configured cooldown limits repeated alerts. Custom temperature rules work independently.
- Review the hottest affected channel in Guard and choose **Review** to inspect Hardware. The app does not control cooling, throttle processes or shut down the computer.

## Updates

- **Check now** contacts the public GitHub Releases API. **Daily** is opt-in and works while the window is hidden. Checks include betas in the latest 30 releases. If the API request fails, the updater tries the public GitHub Atom release feed and the release’s SHA256SUMS file. Both paths depend on GitHub. During rate limits, a countdown shows when API checks can resume. Daily checks retry automatically at reset or after an hour for other failures. Saved offers survive failed checks and restarts. Preferences, retry time, cached version and digest live in the XDG configuration directory under `pulse-guard/updates`.
- A new compatible release triggers a notification. Open **Updates**, read the release notes and select **Install** to download the package. Pulse Guard checks the API digest or published SHA-256 checksum and Debian package name, version and architecture. This relies on trust in this GitHub repository. There is no independent signing key.
- Ubuntu requests administrator approval through PolicyKit for APT. The monitor itself stays unprivileged. No unattended installs. **Restart now** clears in-memory graphs and activates the installed binary.
- GitHub sees normal network request metadata, including the client IP address. Process information and hardware readings are never included.

## Processes

Select a live process, choose **End task**, review its name and PID, then choose **Confirm end** or **Cancel**. Save work first. This sends SIGTERM to one process. An app can ignore it or exit without saving. Ending a browser process can affect several tabs and apps can restart their helpers. History is read-only. Pulse Guard checks ownership and process identity, protects key desktop processes, and uses a Linux process descriptor to avoid signaling a reused PID. No automatic termination or force kill.

## Memory relief

On X11, a memory alert can take you to **Memory relief** if your notification server supports actions. Or choose **Memory relief** in the sidebar. Review the five highest-RSS eligible windows and save your work before using **Request close**. This asks the window manager to close one window. It never sends a kill signal. The app may ignore the request, prompt to save or exit immediately. Closing a browser window may close multiple tabs.

The list uses process memory, which can be shared across windows. It cannot measure recoverable memory or identify idle tabs. Window titles and process IDs are rechecked before a request. On Wayland, **Memory relief** lists live processes by resident memory. Close apps normally where possible. The same confirmed End task action is available here.

## Try it in a minute

1. Open **Guard** and allow about 30 seconds for trend sampling. Use **Test alert** to check desktop notifications.
2. Open **Performance** and click an earlier point on the CPU or memory graph.
3. Switch to **Processes** to see the saved leaders at that moment. Choose **Return to live** when finished.

![Memory and swap history](docs/memory.png)

## Background monitoring

- Close the window to hide it. Pulse continues sampling and sending enabled alerts. Hidden startup defers GTK initialization and WebKit loading. Closing the window releases drawing buffers, the WebKit renderer and its private network session. Once opened, the WebKit library itself remains loaded until exit. Pulse Guard keeps the GTK controls and five minutes of history for reopening. Sessions that block WebKit isolation use the classic GTK interface.
- With the window open, the collector samples every second and refreshes GPU and sensor readings every three seconds. Hidden mode samples every 2.5 seconds by default and refreshes GPU, sensors and root capacity every 20 seconds. Brief spikes can be missed. Opening the window restores the faster cadence on the next cycle.
- The default 2D renderer avoids loading the graphics driver for charts. An explicit GSK_RENDERER environment setting takes precedence.
- Use the mint waveform in the Ubuntu top bar to show Pulse Guard or quit completely. Opening the launcher again also restores the existing instance. Tray support needs a StatusNotifier host such as Ubuntu AppIndicators. Without a session bus Pulse runs in window-only mode.
- Select **Start at login** in **Settings → Background monitoring** to toggle hidden startup at your next graphical sign-in. It defaults to off. The setting is stored in the user configuration directory under `autostart/pulse-guard.desktop`. It points to the running executable. Turn it off before moving or uninstalling the program and re-enable it from the new location if needed.
- Use `./pulse-guard --background` to start hidden for the current session only. `--snapshot` still works independently.

## Explore

- Choose CPU, Memory, GPU, Storage or Network in the Performance sidebar. Sidebar speeds combine both directions. Detailed plots split receive and send or read and write. The CPU grid displays up to 32 logical CPUs. The GPU view shows the first supported active device. The chart grows to five minutes while Pulse runs, including in the background.
- Click a previous point to inspect its saved process leaders. Open Processes to see the saved leaders. Select Return to live to see all current processes. Older samples expire automatically. Sampling can miss short tasks.
- Search by name or PID. Sort descending by CPU, memory or disk activity. Use the arrows to page through 25 results at a time. CPU is a fraction of the whole machine. RSS may include shared memory. A dash means warming up, missing access or missing data.
- Hardware shows PCI graphics, temperatures, root volume capacity, logical CPU loads, swap, disk throughput and interfaces. Virtual interfaces are listed separately and excluded from the network total.

## Build and test

Use Ubuntu 24.04 with cargo, rustc 1.75+, build-essential, libgtk-4-1, libwebkitgtk-6.0-4, libadwaita-1-0, libglib2.0-0t64, libdbusmenu-glib4, libcairo2, coreutils, curl, jq, pkexec, ca-certificates and wmctrl. Install rustfmt for formatting. No Cargo registry download is required.

```sh
cargo test --offline
cargo run --release --offline
./package.sh
```

The Rust UI uses a small hand-written C ABI surface for system libraries. The engine reads procfs and sysfs and calls getconf, df and optionally nvidia-smi. Only the main thread accesses GTK. Snapshots are passed over a bounded channel. Process identity combines PID and start ticks. History stores up to ten leaders per metric and omits command arguments.

## Current limits

NVIDIA needs a working nvidia-smi. Polling skips suspended devices but laptop power behavior needs testing. Intel i915 clock support is partial and utilization is unavailable. AMD busy percentage is experimental. No automatic process termination, per-app network accounting, SMART health or long-term logging. CPU and memory optimization, multi-GPU and distribution testing are ongoing. The beta package is unsigned.

## How the risk indicator works

The default view monitors the current session, including when the window is minimized. Closing the window keeps monitoring active. Quit Pulse Guard ends the session. Startup is optional and no browser extension is installed. Alerts start enabled each session. Use Alerts on to mute, or Test alert for one explicit Ubuntu notification. Desktop delivery depends on notify-send and system notification settings.

The dial displays the highest severity across memory, CPU, storage, GPU and active temperature warnings. It is a rule-based index, not a probability. Green scores below 30 mean no warning. Elevated starts at 30, warning at 50, high risk at 70 and critical at 90. Risk rules are provisional and have not been calibrated across different PCs.

- RAM uses MemAvailable. Pressure readings use the Linux PSI some average over 10 seconds. The memory reserve is the larger of 7% of usable memory and 256 MiB. A median slope over the last 30–60 seconds must show repeated drops, a recent decline and a loss faster than 2 MiB/s before forecasting a reserve crossing within three minutes by default. Forecasts assume the decline continues. A full swap file alone never triggers an alert.
- High CPU risk requires at least 90% CPU usage and 25% CPU waiting time. High storage pressure starts at 30% I/O waiting time. GPU warnings use dedicated VRAM occupancy at 90% and 98%. They are advisory only. Guard does not predict GPU hangs or thermal throttling.
- Adaptive notifications require high risk for 10 seconds. A new episode requires 20 seconds below warning and the configured cooldown since the last notification (five minutes by default). The latest three severity or resource changes appear on the dashboard.
- Review opens a sorted process table or the GPU graph. A process growing by more than 64 MiB is highlighted using PID and start time across snapshots up to about a minute apart. RSS includes shared pages. A large or growing process is a clue, not proof of a leak. Newly started processes may take time to establish a baseline. Browser advice is by process name. No tab titles, URLs or contents are read.

To check the feature safely, wait for the initial 30-second observation period, try Review, open Pulse Guard again and click Test alert. Use cargo test --offline for synthetic low-memory tests without exhausting real RAM.


## License and community

Distributed under [GPL-3.0-only](LICENSE). See [CONTRIBUTING.md](CONTRIBUTING.md) for testing instructions and [SECURITY.md](SECURITY.md) for private reporting guidance.
