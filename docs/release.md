## New in 0.6.0

- Open **Updates** to check GitHub now or opt into daily checks, including public betas. Future upgrades require your approval and Ubuntu authentication.
- Use **Memory relief** on X11 to review high-memory windows and request a normal close. Save your work first. Closing a browser window may close multiple tabs. There is no automatic termination.
- On desktops supporting notification actions, memory alerts can open the window list directly.

## Ubuntu 24.04 LTS · amd64

Quit the previous tray app. Download both the Debian package and SHA256SUMS to the same folder. Verify the checksum reports OK before installing.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.6.0_amd64.deb
pulse-guard
```

The beta is unsigned. Checksums verify integrity against GitHub. Alert thresholds are experimental. Wayland users can review processes manually. Please redact personal details before reporting issues.
