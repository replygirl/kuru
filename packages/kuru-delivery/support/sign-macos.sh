#!/bin/bash
set -euo pipefail
umask 077

: "${KURU_SIGNING_BINARY:?missing private signing executable}"
: "${MACOS_SIGNING_P12_BASE64:?missing signing certificate}"
: "${MACOS_SIGNING_P12_PASSWORD:?missing certificate password}"
: "${MACOS_SIGNING_IDENTITY:?missing Developer ID Application identity}"
: "${APPLE_NOTARY_KEY_P8:?missing notarization Team API key}"
: "${APPLE_NOTARY_KEY_ID:?missing notarization key ID}"
: "${APPLE_NOTARY_ISSUER_ID:?missing notarization issuer ID}"

signing_tmp=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/kuru-signing.XXXXXX")
keychain="$signing_tmp/signing.keychain-db"
original_keychains=()
restore_search_list=false
set_search_list() {
  # Bash 3 with nounset needs the explicit expansion for an empty array.
  security list-keychains -d user -s "$@" ${original_keychains[@]+"${original_keychains[@]}"}
}
cleanup() {
  status=$?
  trap - EXIT
  if "$restore_search_list"; then
    set_search_list || status=1
  fi
  if [ -f "$keychain" ]; then
    security delete-keychain "$keychain" || status=1
  fi
  rm -rf -- "$signing_tmp"
  exit "$status"
}
trap cleanup EXIT

keychain_password=$(openssl rand -hex 32)
printf '%s' "$MACOS_SIGNING_P12_BASE64" | /usr/bin/base64 -D > "$signing_tmp/identity.p12"
printf '%s' "$APPLE_NOTARY_KEY_P8" > "$signing_tmp/AuthKey.p8"
prior_list=$(security list-keychains -d user)
quoted_path='^[[:space:]]*"(.*)"[[:space:]]*$'
while IFS= read -r line; do
  [[ -n "$line" ]] || continue
  if [[ ! "$line" =~ $quoted_path ]]; then
    echo 'Unable to read the current macOS keychain search list.' >&2
    exit 1
  fi
  original_keychains+=("${BASH_REMATCH[1]}")
done <<< "$prior_list"
restore_search_list=true
security create-keychain -p "$keychain_password" "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
security import "$signing_tmp/identity.p12" -k "$keychain" \
  -P "$MACOS_SIGNING_P12_PASSWORD" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k "$keychain_password" "$keychain" >/dev/null
# --keychain scopes identity selection. The certificate chain is resolved
# through the user's search list, including the imported G2 intermediate.
set_search_list "$keychain"
valid_identities=$(security find-identity -v -p codesigning "$keychain")
fingerprint=$(awk '
  $1 ~ /^[0-9]+\)$/ {
    hash = $2
    sub(/^[[:space:]]*[0-9]+\)[[:space:]]+[[:xdigit:]]+[[:space:]]+/, "")
    if ($0 == "\"" ENVIRON["MACOS_SIGNING_IDENTITY"] "\"") print hash
  }
' <<< "$valid_identities")
if [[ ! "$fingerprint" =~ ^[[:xdigit:]]{40}$ ]]; then
  echo 'Expected exactly one valid signing identity matching MACOS_SIGNING_IDENTITY in the temporary keychain.' >&2
  security find-identity -p codesigning "$keychain" >&2
  exit 1
fi
codesign --force --options runtime --timestamp --keychain "$keychain" \
  --sign "$fingerprint" --entitlements "$(dirname "$0")/macos.entitlements" "$KURU_SIGNING_BINARY"
codesign --verify --strict --verbose=2 "$KURU_SIGNING_BINARY"
ditto -c -k --keepParent "$KURU_SIGNING_BINARY" "$signing_tmp/notarization.zip"
xcrun notarytool submit "$signing_tmp/notarization.zip" \
  --key "$signing_tmp/AuthKey.p8" --key-id "$APPLE_NOTARY_KEY_ID" \
  --issuer "$APPLE_NOTARY_ISSUER_ID" --wait --timeout 20m \
  --output-format json > "$signing_tmp/result.json"
jq -e '.status == "Accepted" and (.id | type == "string" and length > 0)' \
  "$signing_tmp/result.json" >/dev/null
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  printf 'Apple notarization accepted: %s\n' "$(jq -r '.id' "$signing_tmp/result.json")" >> "$GITHUB_STEP_SUMMARY"
fi
