#!/usr/bin/env bash
# Try the scripts that make latest.json, without a release.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
dir=$(mktemp -d)
trap 'rm -r "$dir"' EXIT
export TAG=v1.2.3 PUB_DATE=2026-12-30T15:00:00Z GITHUB_REPOSITORY=me/music
platforms=(linux-x86_64 darwin-aarch64 windows-x86_64)
all=("${platforms[@]/#/$dir/}")

fragment() { # PLATFORM SIGNATURE
    jq -n --arg p "$1" --arg s "$2" \
        '{platform: $p, url: "https://github.com/me/music/releases/download/v1.2.3/\($p)", signature: $s}'
}
equal() { # WHAT ACTUAL EXPECTED
    [[ $2 == "$3" ]] || { echo "FAILED: $1: '$2' is not '$3'" >&2; exit 1; }
    echo "ok: $1"
}
fails() { # MESSAGE COMMAND...
    local message=$1 output
    shift
    if output=$("$@" 2>&1); then echo "FAILED: no error: $message" >&2; exit 1; fi
    [[ $output == *"$message"* ]] || { echo "FAILED: '$output' is not '$message'" >&2; exit 1; }
    echo "ok: $message"
}
build=scripts/build-updater-manifest.sh

for platform in "${platforms[@]}"; do fragment "$platform" "sig-$platform" >"$dir/$platform"; done
printf '# New\n\n- "Quotes" & $(things)\n' >"$dir/notes"
"$build" --notes-file "$dir/notes" "${all[@]}" >"$dir/latest.json"
get() { jq -r "$1" "$dir/latest.json"; }
equal "the keys" "$(get 'keys | join(" ")')" "notes platforms pub_date version"
equal "the version has no v" "$(get .version)" 1.2.3
equal "the notes" "$(get .notes)" "$(cat "$dir/notes")"
equal "the date" "$(get .pub_date)" "$PUB_DATE"
equal "the platforms" "$(get '.platforms | keys | join(" ")')" "darwin-aarch64 linux-x86_64 windows-x86_64"
for platform in "${platforms[@]}"; do
    equal "$platform" "$(get ".platforms[\"$platform\"] | \"\(.url) \(.signature)\"")" \
        "https://github.com/me/music/releases/download/v1.2.3/$platform sig-$platform"
done
fragment windows-x86_64-msi sig-msi >"$dir/msi"
equal "more platforms" "$("$build" "${all[@]}" "$dir/msi" | jq '.platforms | length')" 4

fails "no fragment for windows-x86_64" "$build" "${all[@]:0:2}"
fails "is missing or empty" "$build" "${all[@]}" "$dir/nothing"
fails "a platform is there twice" "$build" "${all[@]}" "$dir/msi" "$dir/msi"
fails "is not a vX.Y.Z tag" env TAG=1.2.3 "$build" "${all[@]}"
fails "no address in the release v9.9.9" env TAG=v9.9.9 "$build" "${all[@]}"
fails "is not a time" env PUB_DATE=yesterday "$build" "${all[@]}"
fragment linux-x86_64 " " >"$dir/linux-x86_64"
fails "linux-x86_64 has no signature" "$build" "${all[@]}"

# A signature starts with the id of its key, like the public key.
signature() { # PUBLIC-KEY-LINE
    printf 'untrusted comment: test\n%s\n' "$1" | base64 | tr -d '\n'
}
key=$(jq -r .plugins.updater.pubkey apps/desktop/src-tauri/tauri.conf.json | base64 -d | sed -n 2p)
echo app >"$dir/dsot.AppImage"
signature "$key" >"$dir/dsot.AppImage.sig"
write=scripts/write-updater-fragment.sh
equal "a fragment" "$("$write" linux-x86_64 "$dir/dsot.AppImage" | jq -c .)" \
    "{\"platform\":\"linux-x86_64\",\"url\":\"https://github.com/me/music/releases/download/v1.2.3/dsot.AppImage\",\"signature\":\"$(cat "$dir/dsot.AppImage.sig")\"}"
signature "RWQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" >"$dir/dsot.AppImage.sig"
fails "does not belong to the public key" "$write" linux-x86_64 "$dir/dsot.AppImage"
rm "$dir/dsot.AppImage.sig"
fails "dsot.AppImage.sig is missing or empty" "$write" linux-x86_64 "$dir/dsot.AppImage"
