#!/usr/bin/env bash
# Paket Linux untuk jendela native Slint: .deb (Debian/Ubuntu/Mint) dan
# .tar.gz portable. Binary harus sudah dibangun:
#   cargo build --release --manifest-path rust/Cargo.toml -p lan-drop-desktop
#
# Hasil: dist/lan-drop_<versi>_<arch>.deb
#        dist/lan-drop-<versi>-linux-<arch>.tar.gz
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

bin="rust/target/release/lan-drop-desktop"
if [[ ! -x "$bin" ]]; then
  echo "Binary belum ada: $bin" >&2
  echo "Bangun dulu: cargo build --release --manifest-path rust/Cargo.toml -p lan-drop-desktop" >&2
  exit 1
fi

version="$(python3 -c 'import json; print(json.load(open("package.json"))["version"])')"
arch="$(dpkg --print-architecture)"
out="$root/dist"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
pkg="$stage/pkg"
mkdir -p "$pkg/DEBIAN" "$pkg/usr/bin" \
  "$pkg/usr/share/applications" \
  "$pkg/usr/share/icons/hicolor/128x128/apps" \
  "$pkg/usr/share/icons/hicolor/32x32/apps" \
  "$pkg/usr/share/doc/lan-drop"

install -m 755 "$bin" "$pkg/usr/bin/lan-drop-desktop"
ln -s lan-drop-desktop "$pkg/usr/bin/lan-drop"
cp rust/app/icons/128x128.png "$pkg/usr/share/icons/hicolor/128x128/apps/lan-drop.png"
cp rust/app/icons/32x32.png "$pkg/usr/share/icons/hicolor/32x32/apps/lan-drop.png"
cp LICENSE "$pkg/usr/share/doc/lan-drop/copyright"

desktop="$pkg/usr/share/applications/lan-drop.desktop"
cat > "$desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=LAN Drop
Comment=Kirim file antar perangkat di Wi-Fi yang sama
Exec=lan-drop-desktop
Icon=lan-drop
Terminal=false
Categories=Network;FileTransfer;
EOF
desktop-file-validate "$desktop"

size_kb="$(du -sk "$pkg/usr" | awk '{print $1}')"
cat > "$pkg/DEBIAN/control" <<EOF
Package: lan-drop
Version: ${version}
Section: utils
Priority: optional
Architecture: ${arch}
Maintainer: Godisheree <280493222+Godisheree@users.noreply.github.com>
Installed-Size: ${size_kb}
Depends: libc6, libfontconfig1, libfreetype6, libgcc-s1, libx11-6, zenity
Recommends: ffmpeg
Description: Kirim file antar perangkat di Wi-Fi yang sama
 LAN DROP memindahkan file dan teks antar perangkat di jaringan lokal
 yang sama tanpa akun, internet, atau server luar. Jendela desktop
 native (Slint), server Rust berjalan di proses yang sama.
EOF

mkdir -p "$out"
deb="$out/lan-drop_${version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$pkg" "$deb" >/dev/null

portable="$stage/lan-drop-${version}-linux-${arch}"
mkdir -p "$portable"
install -m 755 "$bin" "$portable/lan-drop-desktop"
cp rust/app/icons/128x128.png "$portable/lan-drop.png"
cp "$desktop" "$portable/lan-drop.desktop"
tar -C "$stage" -czf "$out/lan-drop-${version}-linux-${arch}.tar.gz" "lan-drop-${version}-linux-${arch}"

echo "OK  $deb"
echo "OK  $out/lan-drop-${version}-linux-${arch}.tar.gz"
