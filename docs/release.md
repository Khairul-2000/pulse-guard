Pulse Guard is a Rust desktop monitor with pressure alerts and five minutes of process history.

**Target** Ubuntu 24.04 LTS on amd64. Download the Debian package and SHA256SUMS to the same folder. Check that verification reports OK before installing.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.5.0_amd64.deb
pulse-guard
```

Quit any previous version before upgrading. APT replaces the old pulse-monitor package. The beta is unsigned. Alert thresholds are experimental, Intel GPU utilization is unavailable and the tray requires a StatusNotifier host. Please report false warnings, missing readings and desktop integration problems in Issues. Redact personal information first.
