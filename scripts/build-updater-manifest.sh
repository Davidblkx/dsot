#!/usr/bin/env bash
# Print latest.json, where the desktop app looks for new versions, from the
# parts made by scripts/write-updater-fragment.sh.
#
#   TAG=v0.1.0 PUB_DATE=2026-12-30T15:00:00Z NOTES="..." \
#     scripts/build-updater-manifest.sh [--notes-file FILE] FRAGMENT...
set -euo pipefail

: "${TAG:?has to be the tag of the release}"
: "${PUB_DATE:?has to be the time of the release, such as 2026-12-30T15:00:00Z}"
notes=${NOTES:-}
if [[ ${1:-} == --notes-file ]]; then
    notes=$(cat "${2:?a file is required}")
    shift 2
fi

fail() {
    echo "error: $1" >&2
    exit 1
}

[[ $TAG =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "'$TAG' is not a vX.Y.Z tag"
# The app cannot read a manifest with another kind of date.
[[ $PUB_DATE =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]+)?(Z|[+-][0-9]{2}:[0-9]{2})$ ]] ||
    fail "'$PUB_DATE' is not a time like 2026-12-30T15:00:00Z"
[[ $# -gt 0 ]] || fail "no fragments"
for file in "$@"; do
    [[ -s $file ]] || fail "$file is missing or empty"
done

jq -s --arg tag "$TAG" --arg notes "$notes" --arg pub_date "$PUB_DATE" '
    def is_text: type == "string" and test("\\S");
    def checked:
        if (.signature | is_text | not) then error("\(.platform) has no signature")
        elif (.url | is_text and startswith("https://") and contains("/\($tag)/")) | not
        then error("\(.platform) has no address in the release \($tag)")
        else . end;
    map(.platform) as $names
    | (["linux-x86_64", "darwin-aarch64", "windows-x86_64"] - $names) as $missing
    | if $missing != [] then error("no fragment for \($missing | join(", "))")
      elif ($names | unique | length) != ($names | length) then error("a platform is there twice")
      else . end
    | {
        version: $tag[1:],
        $notes,
        $pub_date,
        platforms: (map(checked | {(.platform): {signature, url}}) | add)
      }
' "$@"
