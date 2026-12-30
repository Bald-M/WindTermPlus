#!/bin/bash
# Build the x86_64 Linux portable archive and Debian package. Other hosts, and
# Linux with --docker, build in Debian 11 so the result runs on glibc 2.31 or later.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
if [[ "$(uname -sm)" != "Linux x86_64" || "${1:-}" == --docker ]]; then
    # Created here so that it is not owned by the container's root user.
    mkdir -p dist
    exec docker run --rm --platform linux/amd64 -v "$root:/work" \
        -v windtermplus-linux-target:/target -v windtermplus-cargo:/usr/local/cargo/registry \
        -e CARGO_TARGET_DIR=/target -e "OWNER=$(id -u):$(id -g)" \
        rust:1-bullseye /work/scripts/build-linux.sh
fi
for tool in cargo objdump dpkg-deb; do
    command -v "$tool" >/dev/null || { echo "缺少 $tool，可改用 --docker 构建。" >&2; exit 1; }
done
version="$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
out="$root/dist"
mkdir -p "$out"
stage="$(mktemp -d "$out/.linux.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"

cargo build --release --locked --target-dir "$target_dir" --bin windterm-plus
binary="$target_dir/release/windterm-plus"
name="WindTermPlus_${version}"
app="$stage/$name"
install -Dm 755 "$binary" "$app/windterm-plus"
install -m 644 assets/portable.txt assets/WindTermPlus.png "$app/"
install -m 644 LICENSE "$app/WindTermPlus-LICENSE.txt"
install -m 644 assets/fonts/LICENSE.txt "$app/RobotoMono-LICENSE.txt"
install -m 644 assets/fonts/*-OFL.txt "$app/"
install -m 644 assets/fonts/NerdFonts-LICENSE.txt "$app/NerdFonts-LICENSE.txt"
install -m 644 assets/icons/agents/LobeHub-LICENSE.txt "$app/LobeHub-LICENSE.txt"
install -m 644 assets/icons/{Brands-NOTICES,Dashboard-LICENSE,Devicon-LICENSE}.txt "$app/"
install -m 644 assets/Syntaxes-NOTICES.txt "$app/"
tar -C "$stage" --owner=0 --group=0 -czf "$stage/portable.tar.gz" "$name"

deb="$stage/deb"
install -Dm 755 "$binary" "$deb/usr/bin/windterm-plus"
install -Dm 644 assets/linux/WindTermPlus.desktop "$deb/usr/share/applications/WindTermPlus.desktop"
install -Dm 644 assets/WindTermPlus.png "$deb/usr/share/icons/hicolor/256x256/apps/windterm-plus.png"
install -Dm 644 assets/WindTermPlus.svg "$deb/usr/share/icons/hicolor/scalable/apps/windterm-plus.svg"
install -Dm 644 LICENSE "$deb/usr/share/doc/windterm-plus/copyright"
install -Dm 644 assets/fonts/LICENSE.txt "$deb/usr/share/doc/windterm-plus/RobotoMono-LICENSE.txt"
install -m 644 assets/fonts/*-OFL.txt "$deb/usr/share/doc/windterm-plus/"
install -Dm 644 assets/fonts/NerdFonts-LICENSE.txt "$deb/usr/share/doc/windterm-plus/NerdFonts-LICENSE.txt"
install -Dm 644 assets/icons/agents/LobeHub-LICENSE.txt "$deb/usr/share/doc/windterm-plus/LobeHub-LICENSE.txt"
install -m 644 assets/icons/{Brands-NOTICES,Dashboard-LICENSE,Devicon-LICENSE}.txt "$deb/usr/share/doc/windterm-plus/"
install -m 644 assets/Syntaxes-NOTICES.txt "$deb/usr/share/doc/windterm-plus/"
glibc="$(objdump -T "$binary" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)"
mkdir "$deb/DEBIAN"
# winit and glutin load the window system libraries at run time.
cat > "$deb/DEBIAN/control" <<CONTROL
Package: windterm-plus
Version: $version
Architecture: amd64
Maintainer: WindTermPlus <windterm-plus@localhost>
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Section: utils
Priority: optional
Depends: libc6 (>= ${glibc#GLIBC_}), libgcc-s1, libgl1, libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, openssh-client
Recommends: ca-certificates, gnome-keyring, libwayland-client0, libwayland-cursor0, libwayland-egl1, fonts-noto-cjk | fonts-wqy-microhei | fonts-wqy-zenhei, xdg-desktop-portal | zenity, xdg-utils
Description: Desktop terminal with SSH and SFTP sessions
 Local shells, SSH and SFTP in tabs and split panes, with scrollback search
 and Chinese input. Connections use the system OpenSSH client.
CONTROL
dpkg-deb --root-owner-group --build "$deb" "$stage/package.deb" >/dev/null

mv -f "$stage/portable.tar.gz" "$out/${name}_Linux_Portable_x86_64.tar.gz"
mv -f "$stage/package.deb" "$out/${name}_Linux_Setup_x86_64.deb"
if [[ -n "${OWNER:-}" ]]; then chown "$OWNER" "$out/$name"_Linux_*; fi
printf '%s\n' "$out/$name"_Linux_*
