## New in 0.6.2

- Use the public GitHub release feed during API outages or rate limits. See the reset countdown, keep saved offers across restarts and retry automatically with Daily enabled.
- Check downloaded packages against the API digest or release checksum, then verify the Debian package identity before requesting approval.
- Receive automatic sustained heat warnings and critical sensor alerts. See **Hardware** for individual channels and limits. Toggle automatic alerts in **Settings → Hardware temperature**. Existing custom rules remain available.

Warnings use reported sensor limits where available and experimental defaults otherwise. Critical alerts require a reported critical threshold. Background hardware readings are about 20 seconds apart. Pulse Guard cannot detect every spike or prevent overheating.

**Upgrading from v0.6.0 or v0.6.1** — Choose **Updates → Check now**, install v0.6.2, authenticate with Ubuntu and choose **Restart now**. Older clients still need API quota for this upgrade. If the API is unavailable, retry later or use the package below.

## Ubuntu 24.04 LTS · amd64

Quit the previous tray app. Download both the Debian package and SHA256SUMS to the same folder. Verify the checksum reports OK before installing.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.6.2_amd64.deb
pulse-guard
```

The beta is unsigned. Checksums verify integrity against GitHub. Alert thresholds are experimental. Wayland users can review processes manually. Please redact personal details before reporting issues.
