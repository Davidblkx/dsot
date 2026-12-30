//! What Rust crates need to know about the Android app they run in.

use std::ffi::c_void;

use android_logger::{AndroidLogger, Config};
use jni::errors::{LogErrorAndDefault, Result};
use jni::objects::{JClass, JObject};
use jni::{Env, EnvUnowned};
use log::{LevelFilter, Log};

pub fn system_log() -> Box<dyn Log> {
    let config = Config::default()
        .with_tag("dsot")
        .with_max_level(LevelFilter::Trace); // filtered before
    Box::new(AndroidLogger::new(config))
}

/// `NativeSetup.install(context)` of the app. Without it, checking
/// certificates fails and the name servers of the device are not known. Has to
/// be called once, with the application context.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pt_davidpires_dsot_data_NativeSetup_install<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
) {
    env.with_env(|env| install(env, context))
        .resolve::<LogErrorAndDefault>();
}

fn install(env: &mut Env<'_>, context: JObject<'_>) -> Result<()> {
    // Never freed, as it has to stay valid until the process ends.
    let global = env.new_global_ref(&context)?.into_raw();
    let vm = env.get_java_vm()?.get_raw();
    // SAFETY: both pointers stay valid until the process ends, and the app
    // calls this once.
    unsafe {
        iroh::dns::install_android_jni_context(vm.cast::<c_void>(), global.cast::<c_void>());
    }
    rustls_platform_verifier::android::init_with_env(env, context)
}
