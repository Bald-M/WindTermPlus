#!/bin/bash
# Print the GitHub release notes for a version: a download table and its changelog section.
set -euo pipefail

version="${1:?用法：scripts/release-notes.sh 版本号}"
cd "$(dirname "$0")/.."
repo=https://github.com/Bald-M/WindTermPlus
# Relative links do not resolve on the release page.
changes="$(awk -v head="## [$version] - " '
    index($0, "## ") == 1 { on = index($0, head) == 1; next }
    on' CHANGELOG.md | sed -E "s#\]\(([^):]+)\)#](${repo}/blob/v${version}/\1)#g")"
[[ -n "${changes//[[:space:]]/}" ]] || { echo "CHANGELOG.md 中没有 $version 的内容。" >&2; exit 1; }
name="WindTermPlus_$version"
cat <<NOTES
## Downloads

| Platform | File |
| --- | --- |
| macOS 11+, Apple Silicon | \`${name}_macOS_arm64.dmg\` |
| macOS 11+, Intel | \`${name}_macOS_x86_64.dmg\` |
| Windows 10 1809+, x86_64 | Installer \`${name}_Windows_Setup_x86_64.exe\` or portable \`${name}_Windows_Portable_x86_64.zip\` |
| Linux, x86_64, glibc 2.31+ | \`${name}_Linux_Setup_x86_64.deb\` or portable \`${name}_Linux_Portable_x86_64.tar.gz\` |
| Source | \`${name}_Source.tar.gz\` |

The packages are not signed by Apple or Microsoft, so the first start needs your confirmation. On macOS, drag the app to Applications and open it once, then choose **System Settings → Privacy & Security → Open Anyway**. On Windows, SmartScreen may show **More info → Run anyway**. Check downloads against \`SHA256SUMS\`.
$changes
NOTES
