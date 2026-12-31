# Changelog

## 0.9.0 · Windows beta

- Add a per-user x64 installer, Start menu entry, optional startup, tray controls and CPU and memory alerts.
- Show local Windows readings, including working sets, process I/O and performance counters for storage, networking and GPU engines when available.
- Build and test the Windows and Ubuntu packages before publishing either asset.

## 0.8.1 · Lower background memory on Ubuntu

- Load WebKitGTK only when the embedded dashboard opens. Tray startup and classic GTK sessions skip it.
- Release the hidden window’s drawing buffers and return unused heap memory on both interfaces.
- Keep five minutes of history, alert rules and process leaders while dropping redundant sensor details from older samples.

## 0.8.0 · Live dashboard and lighter tray monitoring

- Release the web renderer on close and rebuild charts from the monitoring history on reopen.
- Introduce a shared live dashboard with resource cards, history ranges and a pause control.
- Bring health, temperatures and top processes together on Ubuntu. Keep task confirmation in GTK.
- Open local CPU and memory dashboards in the default browser on Windows and macOS.

## 0.7.0 · Architecture preview

- Share the Rust sampling interface, history, risk scoring, prediction, alert rules and thermal monitoring across platforms.
- Separate the Ubuntu desktop, settings files, hardware access, updates and process actions from the portable library.
- Add experimental Windows and macOS CPU and memory snapshots with native CI checks. Ubuntu remains the desktop target.

## 0.6.3 · End task and Wayland memory relief

- Select a live row in **Processes** and choose **End task**. Review the name and PID, then choose **Confirm end** or **Cancel**. Pulse Guard checks ownership and identity and blocks key desktop processes.
- **Memory relief** on Wayland now lists processes by resident memory, largest first. On X11, you can still request that a window close normally.
- The sidebar now has two shortcuts, **Memory relief** and **Settings**. Find **Start at login** and **Quit Pulse Guard** under **Settings → Background monitoring**. Your startup preference stays unchanged.

## 0.6.2 · Reliable update checks and hardware temperature warnings

- Use the public GitHub release feed during API outages or rate limits. See the reset countdown, keep saved offers across restarts and retry automatically with Daily enabled.
- Check downloaded packages against the API digest or release checksum, then verify the Debian package identity before requesting approval.
- Receive automatic sustained heat warnings and critical sensor alerts. See **Hardware** for individual channels and limits. Toggle automatic alerts in **Settings → Hardware temperature**. Existing custom rules remain available.

## 0.6.1 · Settings and custom rules

- Configure sustained CPU, memory, GPU memory and temperature warnings in **Settings**. Custom rules start off and complement the existing pressure alerts.
- Add per-app memory limits such as `chrome=6` in GiB, exclude processes or quiet noncritical resource alerts during games.
- Adjust notification cooldowns, memory forecasts and background sampling. Choose **Apply changes** to save locally. No rule closes apps.

## 0.6.0 · Public beta

- Opt-in daily GitHub release checks and manual checks, including published betas.
- Update notices, package integrity checks and user-authorized APT installation.
- X11 memory relief with explicit window review, identity checks and normal close requests.
- Desktop alert actions for opening the relevant screen where supported.

## 0.5.0 · First public beta

- Unified the Ubuntu package, desktop launcher and Rust executable under Pulse Guard.
- Added a compatibility link for older package-based startup entries, plus version and help commands.
- Added installation checks, contributor documentation and prerelease automation.

The first beta includes the live performance dashboard, recent process history, pressure alerts, tray menu and optional start at login from the development builds.

## 0.4.x · Development builds

Introduced background monitoring, deferred desktop initialization and slower background sampling.
