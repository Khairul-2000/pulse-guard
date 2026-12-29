# Contributing to Pulse Guard

Issues, documentation fixes and small pull requests are welcome. Hardware coverage is a priority, particularly AMD, Intel Xe and hybrid laptops.

## Local development

Fork the repository, clone your fork and create a branch. On Ubuntu 24.04 install the toolchain and runtime libraries.

```sh
sudo apt install cargo rustc rustfmt build-essential libgtk-4-1 libwebkitgtk-6.0-4 libadwaita-1-0 libdbusmenu-glib4 libglib2.0-0t64 libcairo2 libnotify-bin desktop-file-utils curl jq pkexec ca-certificates wmctrl
cargo fmt --check
cargo test --locked --offline
cargo run --locked --offline -- --snapshot
cargo run --locked --offline
desktop-file-validate pulse-guard.desktop
./package.sh
```

Quit any existing Pulse Guard process before testing the GUI. Both versions share the same desktop session ID. The package and SHA256SUMS land in dist/.

## What to test

- Test a quiet desktop and a normal workload. Compare the readings with another monitor over matching intervals. Avoid deliberate memory exhaustion.
- Verify that unavailable values appear as missing and real zeroes remain visible.
- Check the tray after closing the window. Reopen and quit, then confirm login settings were restored.
- For new alert rules add synthetic tests for sustained load, recovery, missing data and brief spikes. Include the expected recommendation.

Keep GTK calls on the main thread. Avoid adding network access, elevated privileges or persistent system logs. Document any new platform dependency. Run the tests and describe what you tested in your pull request.

Before sharing reports, remove usernames, paths, process names, device identifiers and private screenshots. Send security concerns through the route in SECURITY.md.

## Cross-platform development

See [the architecture guide](docs/architecture.md) for the collector contract and platform scope. Run `cargo test --lib --locked --offline` for headless tests. Keep native APIs in the relevant platform module. Test missing readings and counter resets before adding a new sensor. Use synthetic frames for pressure and temperature tests. Native snapshot checks run separately from the Ubuntu package workflow.
