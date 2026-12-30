#!/bin/bash
# Cross-compile the x86_64 Windows portable archive and installer on macOS or Linux.
set -euo pipefail

# Homebrew keeps LLVM, which provides llvm-rc, outside the default path.
export PATH="$PATH:/opt/homebrew/opt/llvm/bin:/usr/local/opt/llvm/bin"
for tool in cargo-xwin llvm-rc makensis zip; do
    command -v "$tool" >/dev/null || { echo "缺少 $tool，见 docs/terminal.md 的打包说明。" >&2; exit 1; }
done
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)"
target=x86_64-pc-windows-msvc
target_dir="${CARGO_TARGET_DIR:-$root/target}/windows"
out="$root/dist"
mkdir -p "$out"
stage="$(mktemp -d "$out/.windows.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT

# A static C runtime runs on machines without the Visual C++ redistributable.
RUSTFLAGS="-C target-feature=+crt-static" \
    cargo xwin build --release --locked --target "$target" --target-dir "$target_dir" --bin windterm-plus
name="WindTermPlus_${version}"
app="$stage/$name"
mkdir "$app"
install -m 755 "$target_dir/$target/release/windterm-plus.exe" "$app/WindTermPlus.exe"
install -m 644 LICENSE "$app/WindTermPlus-LICENSE.txt"
install -m 644 assets/fonts/LICENSE.txt "$app/RobotoMono-LICENSE.txt"
install -m 644 assets/fonts/*-OFL.txt "$app/"
install -m 644 assets/fonts/NerdFonts-LICENSE.txt "$app/NerdFonts-LICENSE.txt"
install -m 644 assets/icons/agents/LobeHub-LICENSE.txt "$app/LobeHub-LICENSE.txt"
install -m 644 assets/icons/{Brands-NOTICES,Dashboard-LICENSE,Devicon-LICENSE}.txt "$app/"
install -m 644 assets/Syntaxes-NOTICES.txt "$app/"
setup="${name}_Windows_Setup_x86_64.exe"
# Homebrew's makensis aborts under the C locale.
LC_ALL=en_US.UTF-8 makensis -V2 -INPUTCHARSET UTF8 "-DVERSION=$version" "-DSTAGE=$app" \
    "-DICON=$root/assets/windows/WindTermPlus.ico" "-DOUTPUT=$stage/$setup" assets/windows/installer.nsi
install -m 644 assets/portable.txt "$app/portable.txt"
(cd "$stage" && zip -qr portable.zip "$name")

mv -f "$stage/portable.zip" "$out/${name}_Windows_Portable_x86_64.zip"
mv -f "$stage/$setup" "$out/$setup"
printf '%s\n' "$out/${name}_Windows_Portable_x86_64.zip" "$out/$setup"
