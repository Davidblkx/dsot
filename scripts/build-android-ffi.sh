#!/usr/bin/env bash
# Build crates/ffi for the Android app. Gradle does this by itself.
#
#   scripts/build-android-ffi.sh                    both, where Gradle puts them
#   scripts/build-android-ffi.sh libs DIR           libdsot_ffi.so for each ABI
#   scripts/build-android-ffi.sh bindings DIR       only the Kotlin code
#
# The libraries need cargo-ndk, the Android NDK 28 or later, and the Rust
# targets of the ABIs. DSOT_ANDROID_ABIS="arm64-v8a,x86_64" builds only those,
# and DSOT_ANDROID_PROFILE=release optimizes them (the default is debug).
set -euo pipefail

MIN_SDK=26
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
generated="$root/apps/android/app/build/generated/ffi"

fail() {
    echo "error: $*" >&2
    exit 1
}

build_libs() {
    local out=$1 abi
    local -a abi_list targets=() profile=()
    case ${DSOT_ANDROID_PROFILE:-debug} in
        debug) ;;
        release) profile=(--release) ;;
        *) fail "DSOT_ANDROID_PROFILE has to be debug or release" ;;
    esac
    local abis=${DSOT_ANDROID_ABIS:-arm64-v8a armeabi-v7a x86_64}
    read -ra abi_list <<<"${abis//,/ }"
    for abi in "${abi_list[@]}"; do
        targets+=(-t "$abi")
    done
    cargo ndk --version >/dev/null 2>&1 ||
        fail "cargo-ndk is missing, install it with: cargo install cargo-ndk"
    mkdir -p "$out"
    # Of an earlier build, maybe for ABIs that are not wanted now.
    find "$out" -mindepth 2 -name libdsot_ffi.so -delete
    # Stripped here, as Gradle only can if it has the same NDK.
    CARGO_PROFILE_DEV_STRIP=symbols CARGO_PROFILE_RELEASE_STRIP=symbols \
        cargo ndk "${targets[@]}" --platform "$MIN_SDK" -o "$out" \
        build ${profile[@]+"${profile[@]}"} --locked --lib -p dsot-ffi
    # Libraries of dependencies are part of it already.
    find "$out" -mindepth 2 -name 'lib*.so' ! -name libdsot_ffi.so -delete
}

# The Kotlin code is made from a library for this computer.
build_bindings() {
    local out=$1 target library
    target=$(cargo metadata --format-version 1 --no-deps |
        sed -E 's/.*"target_directory":"([^"]*)".*/\1/')
    cargo build -p dsot-ffi
    for library in "$target"/debug/libdsot_ffi.{so,dylib}; do
        [[ -f $library ]] || continue
        mkdir -p "$out"
        cargo run --quiet -p dsot-ffi --bin uniffi-bindgen -- generate \
            --library "$library" --language kotlin --no-format --out-dir "$out"
        return
    done
    fail "no library found in $target/debug"
}

out=${2:-}
if [[ -n $out ]]; then
    mkdir -p "$out"
    out=$(cd "$out" && pwd)
fi
cd "$root"
case ${1:-all} in
    all)
        build_bindings "$generated/bindings"
        build_libs "$generated/libs-${DSOT_ANDROID_PROFILE:-debug}"
        ;;
    libs) build_libs "${out:?a folder is required}" ;;
    bindings) build_bindings "${out:?a folder is required}" ;;
    *) fail "unknown command: $1" ;;
esac
