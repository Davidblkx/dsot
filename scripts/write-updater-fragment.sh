#!/usr/bin/env bash
# Print the part of latest.json for one file of a release, which has its
# signature next to it. scripts/build-updater-manifest.sh joins the parts.
#
#   TAG=v0.1.0 GITHUB_REPOSITORY=owner/repo scripts/write-updater-fragment.sh linux-x86_64 FILE
set -euo pipefail

: "${TAG:?has to be the tag of the release}"
: "${GITHUB_REPOSITORY:?has to be the repository, such as owner/repo}"
platform=${1:?a platform is required, such as linux-x86_64}
file=${2:?a file is required}
config="$(dirname "${BASH_SOURCE[0]}")/../apps/desktop/src-tauri/tauri.conf.json"

for needed in "$file" "$file.sig"; do
    [[ -s $needed ]] || { echo "error: $needed is missing or empty" >&2; exit 1; }
done

# The id of a key in base64: the second line of keys and signatures starts with
# two letters and these 8 bytes.
key_id() {
    base64 -d | sed -n 2p | base64 -d | od -An -v -tx1 | tr -d ' \n' | cut -c5-20
}

# The installed apps would refuse the update.
expected=$(jq -r .plugins.updater.pubkey "$config" | tr -d '\r' | key_id)
actual=$(key_id <"$file.sig")
if [[ -z $expected || $actual != "$expected" ]]; then
    echo "error: TAURI_SIGNING_PRIVATE_KEY does not belong to the public key in tauri.conf.json" >&2
    exit 1
fi

jq -n \
    --arg platform "$platform" \
    --arg url "https://github.com/$GITHUB_REPOSITORY/releases/download/$TAG/$(basename "$file")" \
    --arg signature "$(tr -d '\r\n' <"$file.sig")" \
    '{$platform, $url, $signature}'
