## New in 0.6.1

- Configure sustained CPU, memory, GPU memory and temperature warnings in **Settings**. Custom rules start off and complement the existing pressure alerts.
- Add per-app memory limits such as `chrome=6` in GiB, exclude processes or quiet noncritical resource alerts during games.
- Adjust notification cooldowns, memory forecasts and background sampling. Choose **Apply changes** to save locally. No rule closes apps.

**Already running v0.6.0?** Choose **Updates → Check now**, install v0.6.1, authenticate with Ubuntu and choose **Restart now**. Open **Settings** in the sidebar. For a quick test, enable Memory usage with a threshold just below your current reading for 10 seconds. Apply, check the alert, then disable the rule and apply again.

## Ubuntu 24.04 LTS · amd64

Quit the previous tray app. Download both the Debian package and SHA256SUMS to the same folder. Verify the checksum reports OK before installing.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.6.1_amd64.deb
pulse-guard
```

The beta is unsigned. Checksums verify integrity against GitHub. Alert thresholds are experimental. Wayland users can review processes manually. Please redact personal details before reporting issues.
