#!/usr/bin/env bash
# Attach files to a GitHub Release, each with a .sha256 file next to it.
# Signatures (.sig) do not need one.
#
#   TAG=v0.1.0 GH_TOKEN=... scripts/upload-release-assets.sh FILE...
set -euo pipefail

: "${TAG:?has to be the tag of the release}"
[[ $# -gt 0 ]] || { echo "error: no files" >&2; exit 1; }

# macOS and Windows runners do not have the same tools as Linux ones.
sha256() {
    if command -v sha256sum >/dev/null; then sha256sum <"$1"; else shasum -a 256 <"$1"; fi | cut -c1-64
}

assets=()
for file in "$@"; do
    [[ -s $file ]] || { echo "error: $file is missing or empty" >&2; exit 1; }
    assets+=("$file")
    [[ $file != *.sig ]] || continue
    printf '%s  %s\n' "$(sha256 "$file")" "$(basename "$file")" >"$file.sha256"
    cat "$file.sha256"
    assets+=("$file.sha256")
done
gh release upload "$TAG" "${assets[@]}" --clobber
