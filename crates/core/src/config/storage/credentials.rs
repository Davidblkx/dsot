//! `DSOT_S3_<NAME>_ACCESS_KEY_ID` and `DSOT_S3_<NAME>_SECRET_ACCESS_KEY`.

use std::collections::BTreeMap;

use super::{S3BackendConfig, Secret};
use crate::config::ConfigWarning;

const CREDENTIAL_PREFIX: &str = "DSOT_S3_";
const KEY_ID_SUFFIX: &str = "_ACCESS_KEY_ID";
const SECRET_SUFFIX: &str = "_SECRET_ACCESS_KEY";

/// Whether `name` follows the `DSOT_S3_<NAME>_…` pattern of credentials.
pub(in crate::config) fn is_credential_variable(name: &str) -> bool {
    credential_variable(name).is_some()
}

/// Backend part of the variable name, and whether it holds the secret key.
fn credential_variable(name: &str) -> Option<(&str, bool)> {
    let rest = name.strip_prefix(CREDENTIAL_PREFIX)?;
    let secret = rest.strip_suffix(SECRET_SUFFIX).map(|name| (name, true));
    secret.or_else(|| rest.strip_suffix(KEY_ID_SUFFIX).map(|name| (name, false)))
}

pub(super) fn apply(
    backends: &mut BTreeMap<String, S3BackendConfig>,
    env: &[(String, String)],
    warnings: &mut Vec<ConfigWarning>,
) {
    for (variable, value) in env {
        let Some((target, is_secret)) = credential_variable(variable) else {
            continue;
        };
        let mut matched = false;
        for (name, backend) in backends.iter_mut() {
            if !name.replace('-', "_").eq_ignore_ascii_case(target) {
                continue;
            }
            matched = true;
            let field = if is_secret {
                &mut backend.secret_access_key
            } else {
                &mut backend.access_key_id
            };
            *field = Some(Secret::new(value.as_str()));
        }
        if !matched {
            let key = variable.clone();
            warnings.push(ConfigWarning::UnknownKey { key });
        }
    }
}
