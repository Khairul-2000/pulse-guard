## New in 0.6.3

- Select a live row in **Processes** and choose **End task**. Review the name and PID, then choose **Confirm end** or **Cancel**. Pulse Guard checks ownership and identity and blocks key desktop processes.
- **Memory relief** on Wayland now lists processes by resident memory, largest first. On X11, you can still request that a window close normally.
- The sidebar now has two shortcuts, **Memory relief** and **Settings**. Find **Start at login** and **Quit Pulse Guard** under **Settings → Background monitoring**. Your startup preference stays unchanged.

**Save work before ending a task.** Confirming sends SIGTERM to one process. It may ignore the request or exit immediately. Ending a browser process can affect multiple tabs. Pulse Guard never ends tasks automatically.

**Upgrading from v0.6.2** — Choose **Updates → Check now**, select **Install v0.6.3**, authenticate with Ubuntu and choose **Restart now**.

## Ubuntu 24.04 LTS · amd64

Quit the previous tray app. Download both the Debian package and SHA256SUMS to the same folder. Verify the checksum reports OK before installing.

```sh
sha256sum -c SHA256SUMS
sudo apt install ./pulse-guard_0.6.3_amd64.deb
pulse-guard
```

The beta is unsigned. Checksums verify integrity against GitHub. Alert thresholds are experimental. Please redact personal details before reporting issues.
