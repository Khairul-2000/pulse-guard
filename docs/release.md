## Pulse Guard 0.8.0

- See resource graphs, system health, temperatures and top processes together. Pause the display or choose a 30-second, one-minute or five-minute range.
- Close to the tray to release the dashboard renderer. Monitoring and alerts continue. Reopening restores charts from recent history.
- Keep your existing settings and login preference. End task still requires confirmation.

**Upgrade from 0.6.x** by opening **Updates → Check now → Install v0.8.0**. Approve the Ubuntu prompt and choose **Restart now**. Close any standalone preview separately.

The Ubuntu package uses WebKitGTK 6. Sessions that block WebKit isolation retain the classic GTK interface. Windows and macOS have experimental CPU and memory dashboards for source builds only.

## Ubuntu 24.04 LTS · amd64

Quit the previous tray app. Download both the Debian package and SHA256SUMS to the same folder. Verify the checksum reports OK before installing.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.8.0_amd64.deb
pulse-guard
```

The beta is unsigned. Checksums verify integrity against GitHub. Alert thresholds are experimental. Please redact personal details before reporting issues.
