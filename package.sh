#!/bin/sh
set -eu
cd "$(dirname "$0")"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
arch=$(dpkg --print-architecture)
[ "$arch" = amd64 ] || { echo "Beta packaging supports Ubuntu amd64 only" >&2; exit 1; }
cargo build --locked --release --offline
dst=$(mktemp -d)
trap 'rm -rf "$dst"' EXIT
chmod 755 "$dst"
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/pulse-guard" "$dst/usr/bin/pulse-guard"
# Keep startup entries created by the 0.4 Debian package working.
ln -s pulse-guard "$dst/usr/bin/pulse-monitor"
install -Dm644 LICENSE "$dst/usr/share/doc/pulse-guard/copyright"
install -Dm644 pulse-guard.desktop "$dst/usr/share/applications/pulse-guard.desktop"
install -Dm644 pulse-guard.svg "$dst/usr/share/icons/hicolor/scalable/apps/pulse-guard.svg"
mkdir -p "$dst/DEBIAN" dist
cat > "$dst/DEBIAN/control" <<CONTROL
Package: pulse-guard
Version: $version
Architecture: $arch
Maintainer: Khairul-2000 <85776185+Khairul-2000@users.noreply.github.com>
Homepage: https://github.com/Khairul-2000/pulse-guard
Depends: libc6 (>= 2.39), libgcc-s1, libwebkitgtk-6.0-4, libgtk-4-1 (>= 4.14), libadwaita-1-0 (>= 1.5), libcairo2, libglib2.0-0t64, libdbusmenu-glib4, coreutils, curl, jq, pkexec, ca-certificates, wmctrl
Recommends: libnotify-bin
Conflicts: pulse-monitor (<< 0.5.0)
Replaces: pulse-monitor (<< 0.5.0)
Section: utils
Priority: optional
Description: Pulse Guard desktop resource monitor for Linux
 Inspect recent CPU, memory, GPU, network and disk activity.
 Receive local warnings about sustained resource pressure.
CONTROL
file="pulse-guard_${version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$dst" "dist/$file"
(cd dist && sha256sum "$file" > SHA256SUMS)
