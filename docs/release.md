## Pulse Guard 0.9.0 · Windows public beta

[Windows x64 installer](https://github.com/Khairul-2000/pulse-guard/releases/download/v0.9.0/pulse-guard_0.9.0_windows_x64_setup.exe) · [Portable ZIP](https://github.com/Khairul-2000/pulse-guard/releases/download/v0.9.0/pulse-guard_0.9.0_windows_x64_portable.zip) · [SHA-256 checksums](https://github.com/Khairul-2000/pulse-guard/releases/download/v0.9.0/SHA256SUMS-Windows.txt)

Download `pulse-guard_0.9.0_windows_x64_setup.exe` and `SHA256SUMS-Windows.txt` on a Windows 10 or 11 x64 PC. Compare the installer hash with the checksum file in PowerShell.

```powershell
Get-FileHash .\pulse-guard_0.9.0_windows_x64_setup.exe -Algorithm SHA256
```

Run the unsigned installer only if you trust its source. Choose whether to start at sign-in. Launch Pulse Guard from Start to open the local dashboard. Closing the browser tab leaves monitoring active. Right-click the tray icon to quit before upgrading or removing the app.

For portable use, extract the ZIP and open `pulse-guard.exe` from the extracted folder. Keep the icon alongside the app.

Windows includes live CPU and memory, a searchable read-only process list and tray alerts. GPU, disk and network activity depend on performance counters. Windows temperature alerts, End task, custom rules and automatic updates are not included in this beta.

## Ubuntu 24.04 LTS · amd64

The existing Linux dashboard, custom rules, tray and updates remain available. Use **Updates → Check now → Install v0.9.0** and restart after approval. For a manual install, download the Debian package and `SHA256SUMS` from this release, verify the checksum and install the package.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.9.0_amd64.deb
```

Both installers are unsigned. Report issues without personal process names, device identifiers or local dashboard URLs.

[Send beta feedback](https://github.com/Khairul-2000/pulse-guard/issues/new?template=beta-feedback.md) with your Windows version, install method and steps to reproduce.
