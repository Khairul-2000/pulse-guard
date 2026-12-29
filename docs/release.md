## Pulse Guard 0.8.1

This Ubuntu update reduces the memory used by background monitoring.

- Start at login without loading the WebKit dashboard library. Classic GTK sessions also skip that library.
- Close the window to release drawing buffers. Reopen from the tray to see your recent charts.
- Keep existing settings, five-minute history, temperature alerts, custom rules and the same sampling intervals.

Savings are largest before opening the dashboard. After opening it, WebKit libraries stay loaded until you quit.

**Upgrade from 0.8.0 or 0.6.x** through **Updates → Check now → Install v0.8.1**. Approve the Ubuntu prompt and choose **Restart now**.

The Ubuntu package uses WebKitGTK 6. Sessions that block WebKit isolation retain the classic GTK interface. Windows and macOS have experimental CPU and memory dashboards for source builds only.

## Ubuntu 24.04 LTS · amd64

Quit the previous tray app. Download both the Debian package and SHA256SUMS to the same folder. Verify the checksum reports OK before installing.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.8.1_amd64.deb
pulse-guard
```

The beta is unsigned. Checksums verify integrity against GitHub. Alert thresholds are experimental. Please redact personal details before reporting issues.
