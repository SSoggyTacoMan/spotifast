#!/bin/bash
# Run only on a fresh GitHub-hosted Mac after reviewing the workflow and ref.
set -euo pipefail
umask 077
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
app="${1:?expected Spotifast.app}"
[[ -d "$app" && ! -L "$app" ]]
identity=CCBC845559266A52D623D38F331CC83797217BEA
fingerprint=6eaaaebe4b2bba33ac9a1594a7f589dc97d958e2cf970fa32403ca7ab73cbad2
requirement="identifier \"rocks.spotifast.Spotifast\" and certificate leaf = H\"$identity\""
verify() {
    codesign --verify --strict --all-architectures --test-requirement "=$requirement" "$app"
    codesign -d -r- "$app"
}

if [[ "${2:-}" == --verify ]]; then
    verify
    exit
fi
: "${SPOTIFAST_SIGNING_P12:?}" "${SPOTIFAST_SIGNING_PASSWORD:?}"
work=$(mktemp -d "$RUNNER_TEMP/spotifast-sign.XXXXXXXX")
chain="$work/signing.keychain-db"
cleanup() {
    security delete-keychain "$chain" >/dev/null 2>&1 || true
    rm -rf "$work"
}
trap cleanup EXIT
printf '%s' "$SPOTIFAST_SIGNING_P12" | /usr/bin/base64 -D > "$work/identity.p12"
unset SPOTIFAST_SIGNING_P12
password=$(openssl rand -hex 32)
echo "::add-mask::$password"
security create-keychain -p "$password" "$chain"
security unlock-keychain -p "$password" "$chain"
security import "$work/identity.p12" -P "$SPOTIFAST_SIGNING_PASSWORD" \
    -k "$chain" -T /usr/bin/codesign >/dev/null
unset SPOTIFAST_SIGNING_PASSWORD
rm "$work/identity.p12"
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$chain" >/dev/null
security find-certificate -c 'Spotifast Project Signing' -p "$chain" |
    openssl x509 -outform DER > "$work/public.cer"
[[ "$(shasum -a 256 "$work/public.cer" | cut -d' ' -f1)" == "$fingerprint" ]]
# A stable designated requirement lets Keychain distinguish our updates
# from an unrelated binary with the same bundle identifier.
codesign --force --keychain "$chain" --sign "$identity" --timestamp=none \
    --requirements "=designated => $requirement" "$app"
verify
