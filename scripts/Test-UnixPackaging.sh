#!/usr/bin/env bash
# Exercise the package's real source-copy routine without rebuilding binaries.
set -euo pipefail
project=$(cd "$(dirname "$0")/.." && pwd)
fixture=$(mktemp -d "${TMPDIR:-/tmp}/de-package-test.XXXXXX")
trap 'rm -rf -- "$fixture"' EXIT
# Exercise public Mac preflight even on a Linux host, before builds or signing.
mkdir "$fixture/bin"
printf '%s\n' '#!/bin/sh' 'printf "%s\n" "host: aarch64-apple-darwin"' > "$fixture/bin/rustc"
chmod +x "$fixture/bin/rustc"
if PATH="$fixture/bin:$PATH" DOWNLOAD_ENGINE_MAC_SIGN_IDENTITY=- DOWNLOAD_ENGINE_MAC_NOTARY_PROFILE= \
    bash "$project/scripts/Package-Unix.sh" "$fixture/public" > "$fixture/error" 2>&1; then
  echo 'Public Mac build accepted an ad-hoc identity' >&2; exit 1
fi
grep -Fq 'Public Mac packages require the isolated Sign macOS release workflow' "$fixture/error"
test ! -e "$fixture/public"
printf 'Public Mac packaging refused an ad-hoc identity before creating output.\n'
load_package_function() {
  awk -v start="$1() {" '$0 == start {copy=1} copy {print} copy && /^\}/ {exit}' \
    "$project/scripts/${2:-Package-Unix.sh}" > "$fixture/function.sh"
  grep -Fxq "$1() {" "$fixture/function.sh"
  source "$fixture/function.sh"
}
load_package_function require_accepted_notarization Sign-MacRelease.sh
printf '%s' '{"status":"Accepted"}' > "$fixture/notary.json"
require_accepted_notarization "$fixture/notary.json"
for reply in '{"status":"Invalid"}' '{"status":"In Progress"}' '{}' 'null' '' 'malformed'; do
  printf '%s' "$reply" > "$fixture/notary.json"
  if require_accepted_notarization "$fixture/notary.json" 2>/dev/null; then echo 'Invalid notary result accepted' >&2; exit 1; fi
done
printf 'Only an accepted notarization result can proceed to stapling.\n'
load_package_function copy_source_tree
root="$fixture/source"
work="$fixture/work"
mkdir -p "$root/scripts" "$root/examples/nested" "$work"
inventory="$root/scripts/release-source-inventory.json"
printf '%s\n' '{"files":["examples/nested/reviewed.lua"]}' > "$inventory"
printf '%s\n' 'return 42' > "$root/examples/nested/reviewed.lua"
printf '%s\n' 'private test fixture' > "$root/examples/unlisted.data"
copy_source_tree examples "$fixture/output"
cmp "$root/examples/nested/reviewed.lua" "$fixture/output/nested/reviewed.lua"
test ! -e "$fixture/output/unlisted.data"

# A source file or any of its parent folders must not escape the checkout.
mv "$root/examples/nested/reviewed.lua" "$fixture/original.lua"
ln -s "$fixture/original.lua" "$root/examples/nested/reviewed.lua"
if copy_source_tree examples "$fixture/file-symlink" > "$fixture/error" 2>&1; then
  echo 'Source file symlink accepted' >&2; exit 1
fi
grep -Fq 'Source symlink refused' "$fixture/error"
test ! -e "$fixture/file-symlink/nested/reviewed.lua"
mv "$root/examples/nested" "$fixture/nested"
ln -s "$fixture/nested" "$root/examples/nested"
if copy_source_tree examples "$fixture/folder-symlink" > "$fixture/error" 2>&1; then
  echo 'Source folder symlink accepted' >&2; exit 1
fi
grep -Fq 'Source symlink refused' "$fixture/error"

printf '%s\n' '{"files":["examples/../../original.lua"]}' > "$inventory"
if copy_source_tree examples "$fixture/traversal" > "$fixture/error" 2>&1; then
  echo 'Source traversal accepted' >&2; exit 1
fi
grep -Fq 'Invalid source inventory path' "$fixture/error"
printf '%s\n' '{"files":[]}' > "$inventory"
if copy_source_tree examples "$fixture/empty" > "$fixture/error" 2>&1; then
  echo 'Empty source inventory accepted' >&2; exit 1
fi
grep -Fq 'No reviewed source files' "$fixture/error"
printf 'Reviewed files copied; unlisted files, symlinks, traversal and empty inventories rejected.\n'

load_package_function copy_media_build_record
record_source="$fixture/record-source"
mkdir "$record_source"
for record in binaries.sha256 compiler-version.log config_components.h config.h config.mak ffmpeg-version.log hdr-metadata-test.log vorbis-init-test.log x264-config.mak; do
  printf 'reviewed record\n' > "$record_source/$record"
done
printf 'CI_SAMPLE_SECRET=synthetic-value-never-export\n' > "$record_source/config.log"
printf 'unreviewed file\n' > "$record_source/extra.data"
copy_media_build_record "$record_source" "$fixture/records"
test "$(find "$fixture/records" -type f | wc -l | tr -d ' ')" -eq 9
cmp "$record_source/vorbis-init-test.log" "$fixture/records/vorbis-init-test.log"
test ! -e "$fixture/records/config.log"
test ! -e "$fixture/records/extra.data"
mv "$record_source/config.h" "$fixture/header"
ln -s "$fixture/header" "$record_source/config.h"
if copy_media_build_record "$record_source" "$fixture/linked-records" > "$fixture/error" 2>&1; then
  echo 'Build record symlink accepted' >&2; exit 1
fi
grep -Fq 'Missing or linked native build record' "$fixture/error"
printf 'Native build records copied; environment dumps, extras and symlinks excluded.\n'
