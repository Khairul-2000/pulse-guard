# Changelog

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
