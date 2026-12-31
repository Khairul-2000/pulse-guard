# Pulse Guard 0.9.0 for Windows

This beta targets Windows 10 and 11 on x64 PCs. The application runs under your account. The beta installer is unsigned. Download only from a trusted source and check the SHA-256 digest before running it. Follow your organization's software policies.

## Install

1. Run `pulse-guard_0.9.0_windows_x64_setup.exe`. Setup creates a Start menu entry for the current user. Select **Start in the tray when I sign in** if you want automatic monitoring.
2. Launch **Pulse Guard**. A local dashboard opens in your default browser. Allow a few seconds for rate counters to warm up.
3. Close the tab to keep monitoring in the background. Click the tray icon to reopen. Right-click it and select **Quit Pulse Guard** to stop monitoring.
4. Quit before upgrading or uninstalling. To remove the app, open Windows Settings, find Pulse Guard in the installed apps list and choose **Uninstall**.

For the portable build, extract the entire ZIP and open `pulse-guard.exe`. Keep the icon alongside it. The portable build needs no setup. Quit from the tray before deleting the extracted folder.

## What to test

- Compare CPU and RAM with Task Manager. Guard watches for sustained CPU load and memory pressure. It uses a rolling trend to estimate when available memory could run low. Windows notification settings can suppress tray alerts.
- Check disk read/write and network receive/send while copying a file. Network rates include virtual interfaces. GPU activity represents the busiest reported engine across adapters. A dash means unavailable or warming up.
- Search the process list by name or PID. Memory is working set. I/O includes operations beyond disk access. Protected processes may hide their counters.
- Try the 30-second, one-minute and five-minute views. Graph history builds while the tab is active. Background monitoring continues with slower sampling and skips process enumeration.

The Windows beta is read-only. It has no End task, temperature alerts, custom rules or in-app updater yet. Use the installer for upgrades.

## Privacy

The tray app serves its dashboard and samples on 127.0.0.1 with a random port and session path. The URL can grant access to process names on your PC while the app runs. Keep it private. Your browser may retain it in history. Quit Pulse Guard to end the session. No cloud account, telemetry or external web assets are required.

## Build

Use a Windows x64 Rust toolchain, Visual Studio C++ build tools and NSIS 3. Run these commands in PowerShell from the repository root.

```powershell
cargo test --locked --offline
cargo build --release --locked --offline
./packaging/windows/build.ps1
```

The installer, portable ZIP and checksum file are in `dist`. The desktop workflow also tests installing the package, taking a snapshot and uninstalling it on a clean Windows runner.
