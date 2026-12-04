#!/usr/bin/env bash
# Executed only in a protected signing job after verifying the input artifact.
# The payload is data. No executable or script from it runs on this machine.
set -euo pipefail
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
umask 077
mode=${1:?Expected media or app}
input=${2:?Missing input directory}
[[ $mode == media || $mode == app ]]
[[ $GITHUB_REF_NAME =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ && $TEAM_ID =~ ^[A-Z0-9]{10}$ ]]
case "$ARCH" in arm64) cpu=arm64 ;; x64) cpu=x86_64 ;; *) exit 1 ;; esac
work=$(mktemp -d "$RUNNER_TEMP/de-signing.XXXXXX")
keychain="$work/signing.keychain-db"
cleanup() {
  if [[ -f "$keychain" ]]; then /usr/bin/security delete-keychain "$keychain"; fi
  rm -rf -- "$work"
}
trap cleanup EXIT
password=$(/usr/bin/openssl rand -hex 32)
/usr/bin/security create-keychain -p "$password" "$keychain"
/usr/bin/security unlock-keychain -p "$password" "$keychain"
printf '%s' "${CERTIFICATE:?Missing signing certificate}" | /usr/bin/base64 -D > "$work/cert.p12"
/usr/bin/security import "$work/cert.p12" -k "$keychain" -P "${CERTIFICATE_PASSWORD:?Missing certificate password}" -T /usr/bin/codesign
rm "$work/cert.p12"
unset CERTIFICATE CERTIFICATE_PASSWORD
/usr/bin/security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
unset password
# Key material stays inside the mode-0700 work directory. Public bundle files
# created by codesign must also be readable by other accounts after installation.
umask 022
/usr/bin/security list-keychains -d user -s "$keychain" "$HOME/Library/Keychains/login.keychain-db"
identity=$(/usr/bin/security find-identity -v -p codesigning "$keychain" | awk '/"Developer ID Application: / {print $2}')
[[ $identity =~ ^[[:xdigit:]]{40}$ ]] || { echo 'Expected one Developer ID Application identity' >&2; exit 1; }
requirement="anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"$TEAM_ID\""
sign() {
  /usr/bin/codesign --force --options runtime --timestamp --keychain "$keychain" --sign "$identity" "$1"
  /usr/bin/codesign --verify --strict -R="$requirement" "$1"
}
require_accepted_notarization() {
  perl -MJSON::PP -e 'local $/; my $r=decode_json(<>); ref($r) eq "HASH" && ($r->{status} // "") eq "Accepted" or die "Apple did not accept the bundle\n"' "$1"
}
if [[ $mode == media ]]; then
  cd "$input"
  for file in ffmpeg lame; do
    /usr/bin/lipo -verify_arch "$cpu" "$file"
    chmod 755 "$file"
    sign "$file"
  done
  /usr/bin/shasum -a 256 ffmpeg ffprobe lame > build-record/binaries.sha256
  awk '$2 == "ffmpeg" || $2 == "lame" {print $2 "=" $1}' build-record/binaries.sha256 >> "$GITHUB_OUTPUT"
  exit 0
fi

app="$input/Download Engine.app"
programs="$app/Contents/MacOS"
media="$app/Contents/Resources/tools/ffmpeg"
version=${GITHUB_REF_NAME#v}
plist="$app/Contents/Info.plist"
[[ $(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist") == de ]]
[[ $(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist") == com.xetro.downloadengine ]]
[[ $(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist") == "$version" ]]
[[ $(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$plist") == "$version" ]]
# The app was built against these exact signed helpers. Signing them again
# would change their bytes and invalidate the runtime pins.
[[ $FFMPEG_DIGEST =~ ^[a-f0-9]{64}$ && $LAME_DIGEST =~ ^[a-f0-9]{64}$ ]]
(cd "$media" && printf '%s  ffmpeg\n%s  lame\n' "$FFMPEG_DIGEST" "$LAME_DIGEST" | /usr/bin/shasum -a 256 -c -)
for file in "$media/ffmpeg" "$media/lame"; do
  chmod 755 "$file"
  /usr/bin/codesign --verify --strict -R="$requirement" "$file"
done
for file in de de-cli de-host de-torrent; do
  /usr/bin/lipo -verify_arch "$cpu" "$programs/$file"
  chmod 755 "$programs/$file"
done
for file in de-cli de-host de-torrent; do sign "$programs/$file"; done
sign "$app"
/usr/bin/codesign --verify --deep --strict "$app"
/usr/bin/ditto -c -k --keepParent "$app" "$work/submission.zip"
(umask 077; printf '%s' "${NOTARY_KEY:?Missing notary key}" | /usr/bin/base64 -D > "$work/auth.p8")
unset NOTARY_KEY
/usr/bin/xcrun notarytool submit "$work/submission.zip" --wait --output-format json \
  --key "$work/auth.p8" --key-id "${KEY_ID:?}" --issuer "${ISSUER:?}" > "$work/notary.json"
require_accepted_notarization "$work/notary.json"
/usr/bin/xcrun stapler staple "$app"
/usr/bin/xcrun stapler validate "$app"
/usr/sbin/spctl --assess --type execute "$app"
output="$RUNNER_TEMP/signed"
mkdir "$output"
name="DownloadEngine-$version-macos-$ARCH.zip"
/usr/bin/ditto -c -k --keepParent "$app" "$output/$name"
(cd "$output" && /usr/bin/shasum -a 256 "$name" > "$name.sha256")
