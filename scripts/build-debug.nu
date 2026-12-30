#!/usr/bin/env nu
# Debug builds for this computer, or for a phone that is connected to it.
#
#   nu scripts/build-debug.nu cli
#   nu scripts/build-debug.nu android --abis "arm64-v8a,x86_64" --install

const ROOT = path self ..

# Show what can be built.
def main []: nothing -> nothing {
    help main
}

# Build the `dsot` command.
def "main cli" []: nothing -> nothing {
    build-cli | show
}

# Build the web interface, and its zip file for `dsot web install`.
def "main web" []: nothing -> nothing {
    build-web | show
}

# Build the desktop app, which contains the web interface.
def "main desktop" [
    --bundle # Also make installers, which takes longer
]: nothing -> nothing {
    build-desktop $bundle | show
}

# Build the Android app.
def "main android" [
    --abis: string = "arm64-v8a" # Separated by commas; emulators need x86_64
    --install # Install it with adb
]: nothing -> nothing {
    if $install { need adb "install the platform tools of the Android SDK" }
    let built = build-android $abis
    if $install { ^adb install -r $built.0.path }
    $built | show
}

# Build everything.
def "main all" [
    --abis: string = "arm64-v8a" # For Android, separated by commas
]: nothing -> nothing {
    # Fail now, and not after building half of it.
    need-cargo
    need-npm
    need-android
    [(build-cli) (build-web) (build-desktop false) (build-android $abis)] | flatten | show
}

def build-cli []: nothing -> table {
    need-cargo
    cd $ROOT
    ^cargo build -p dsot-cli
    [(artifact cli (target-dir Cargo.toml | path join debug (exe dsot)))]
}

def build-web []: nothing -> table {
    need-npm
    cd ($ROOT | path join apps web)
    npm-install
    # Builds the interface as well.
    ^npm run package:zip
    let version = open package.json | get version
    [
        (artifact web ($env.PWD | path join dist))
        (artifact web ($env.PWD | path join dist-bundle $"dsot-web-v($version).zip"))
    ]
}

def build-desktop [bundle: bool]: nothing -> table {
    need-cargo
    need-npm
    cd ($ROOT | path join apps web)
    npm-install
    cd ($ROOT | path join apps desktop)
    npm-install
    # Tauri builds the web interface first.
    # The files for automatic updates need the signing key of the releases.
    let no_updates = '{"bundle":{"createUpdaterArtifacts":false}}'
    ^npm run build -- --debug ...(if $bundle { ["--config" $no_updates] } else { ["--no-bundle"] })
    let debug = target-dir src-tauri/Cargo.toml | path join debug
    [(artifact desktop ($debug | path join (exe dsot-desktop)))]
    | append (if $bundle { [(artifact desktop ($debug | path join bundle))] } else { [] })
}

def build-android [abis: string]: nothing -> table {
    need-android
    cd ($ROOT | path join apps android)
    let gradlew = if $nu.os-info.name == "windows" { "gradlew.bat" } else { "gradlew" }
    ^($env.PWD | path join $gradlew) :app:assembleDebug $"-Pdsot.abis=($abis)"
    [(artifact android ($env.PWD | path join app build outputs apk debug app-debug.apk))]
}

def npm-install []: nothing -> nothing {
    if not ("node_modules" | path exists) { ^npm ci }
}

# Where Cargo puts its files, which its settings can change.
def target-dir [manifest: string]: nothing -> string {
    ^cargo metadata --format-version 1 --no-deps --manifest-path $manifest
    | from json
    | get target_directory
}

def exe [name: string]: nothing -> string {
    if $nu.os-info.name == "windows" { $"($name).exe" } else { $name }
}

def artifact [target: string, path: string]: nothing -> record {
    if not ($path | path exists) {
        error make --unspanned { msg: $"the build did not make ($path)" }
    }
    { target: $target, path: $path }
}

def show []: table -> nothing {
    # Wide enough to keep paths on one line, so that they can be copied.
    print ($in | table --index false --width 400)
}

def need [tool: string, how: string]: nothing -> nothing {
    if (which $tool | is-empty) {
        error make --unspanned { msg: $"($tool) is missing: ($how)" }
    }
}

def need-cargo []: nothing -> nothing {
    need cargo "install Rust from https://rustup.rs"
}

def need-npm []: nothing -> nothing {
    need npm "install Node.js 22 or later from https://nodejs.org"
}

def need-android []: nothing -> nothing {
    need-cargo
    need cargo-ndk "install it with `cargo install cargo-ndk`"
    # Gradle uses JAVA_HOME before it looks for a `java` command.
    if ($env.JAVA_HOME? | is-empty) { need java "install JDK 17 or later" }
}
