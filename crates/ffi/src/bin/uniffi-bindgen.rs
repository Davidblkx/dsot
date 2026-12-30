//! Writes the Kotlin side of this crate, see `scripts/build-android-ffi.sh`.

fn main() {
    uniffi::uniffi_bindgen_main();
}
