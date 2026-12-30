#!/usr/bin/env bash
# Check that everything that is released has the version of a tag.
#
#   scripts/check-release-version.sh v0.1.0
set -euo pipefail

tag=${1:?a tag is required, such as v0.1.0}
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# GitHub shows lines that start with ::error:: on the page of the run.
prefix="error: "
[[ -z ${GITHUB_ACTIONS:-} ]] || prefix="::error::"

if ! [[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "$prefix'$tag' is not a vX.Y.Z tag" >&2
    exit 1
fi

failed=0
check() {
    local file=$1 version=$2
    if [[ "v$version" == "$tag" ]]; then
        echo "ok: $file"
    else
        echo "${prefix}the version in $file is '$version', but the tag is '$tag'" >&2
        failed=1
    fi
}

# The first "version" of these JSON files is their own.
json_version() {
    sed -n 's/^ *"version": "\(.*\)",\{0,1\}$/\1/p' "$1" | head -n 1
}

check Cargo.toml "$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)"
for file in apps/web/package.json apps/desktop/src-tauri/tauri.conf.json; do
    check "$file" "$(json_version "$file")"
done
gradle=apps/android/app/build.gradle.kts
check "$gradle" "$(sed -n 's/^ *versionName = "\(.*\)"$/\1/p' "$gradle")"
exit "$failed"
