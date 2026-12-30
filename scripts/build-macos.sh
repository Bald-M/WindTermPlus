#!/bin/bash
# Assemble a local, ad-hoc signed macOS application from the locked Rust build.
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
    echo "此脚本需要 macOS。" >&2
    exit 1
fi
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
out="$root/dist"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
app="$out/WindTermPlus.app"
version="$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)"
[[ -n "$version" ]]
mkdir -p "$out"
stage="$(mktemp -d "$out/.macos.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT

# Pin the host so a configured build target cannot leave a stale binary to package.
host="$(rustc -vV | awk '/^host: / { print $2 }')"
[[ "$host" == *-apple-darwin ]]
cargo build --release --locked --target "$host" --target-dir "$target_dir" --bin windterm-plus
contents="$stage/WindTermPlus.app/Contents"
icons="$stage/WindTermPlus.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources/zh-Hans.lproj" "$icons"
install -m 755 "$target_dir/$host/release/windterm-plus" "$contents/MacOS/WindTermPlus"
install -m 644 LICENSE "$contents/Resources/WindTermPlus-LICENSE.txt"
install -m 644 assets/fonts/LICENSE.txt "$contents/Resources/RobotoMono-LICENSE.txt"
install -m 644 assets/fonts/*-OFL.txt "$contents/Resources/"
install -m 644 assets/fonts/NerdFonts-LICENSE.txt "$contents/Resources/NerdFonts-LICENSE.txt"
install -m 644 assets/icons/agents/LobeHub-LICENSE.txt "$contents/Resources/LobeHub-LICENSE.txt"
install -m 644 assets/icons/{Brands-NOTICES,Dashboard-LICENSE,Devicon-LICENSE}.txt "$contents/Resources/"
install -m 644 assets/Syntaxes-NOTICES.txt "$contents/Resources/"
install -m 644 assets/Info.plist "$contents/Info.plist"
install -m 644 assets/zh-Hans.lproj/InfoPlist.strings "$contents/Resources/zh-Hans.lproj/InfoPlist.strings"
for key in CFBundleVersion CFBundleShortVersionString; do
    plutil -replace "$key" -string "$version" "$contents/Info.plist"
done
plutil -lint "$contents/Info.plist" "$contents/Resources/zh-Hans.lproj/InfoPlist.strings"
sips -s format png assets/WindTermPlus.svg --out "$stage/icon.png" >/dev/null
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$stage/icon.png" --out "$icons/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size*2))" "$((size*2))" "$stage/icon.png" --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$contents/Resources/WindTermPlus.icns"
codesign --force --sign - "$stage/WindTermPlus.app"
codesign --verify --strict --deep --verbose=2 "$stage/WindTermPlus.app"
ditto -c -k --norsrc --keepParent "$stage/WindTermPlus.app" "$stage/WindTermPlus.zip"

# Replace only a previous bundle built by this script, after the new one verifies.
if [[ -e "$app" || -L "$app" ]]; then
    if [[ -L "$app" || "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" != local.windtermplus.desktop ]]; then
        echo "目标路径已存在其他应用或符号链接，已停止。" >&2
        exit 1
    fi
    mv "$app" "$stage/previous.app"
fi
if ! mv "$stage/WindTermPlus.app" "$app"; then
    if [[ -d "$stage/previous.app" ]]; then mv "$stage/previous.app" "$app"; fi
    exit 1
fi
mv -f "$stage/WindTermPlus.zip" "$out/WindTermPlus.zip"
printf 'WindTermPlus %s\n%s\n%s\n' "$version" "$app" "$out/WindTermPlus.zip"
