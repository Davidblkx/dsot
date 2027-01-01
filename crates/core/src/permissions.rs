//! Permissions of files.

use std::io::{self, ErrorKind};
use std::path::Path;

/// Accept that a file system refuses every change of permissions, even to the
/// owner, as those with ACLs may do. The file then has the usual ones of a new
/// file. `path` is only used to describe it.
pub(crate) fn allow_permission_refusal(path: &Path, result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::PermissionDenied | ErrorKind::Unsupported
            ) =>
        {
            log::debug!("cannot copy the permissions of {}: {error}", path.display());
            Ok(())
        }
        result => result,
    }
}

/// Keep other users of this computer from reading a file, which is created if
/// there is none.
pub(crate) fn make_private(path: &Path) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        let private = std::os::unix::fs::PermissionsExt::from_mode(0o600);
        allow_permission_refusal(path, file.set_permissions(private))?;
    }
    drop(file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_refusals_are_accepted() {
        let path = Path::new("config.toml");
        assert!(allow_permission_refusal(path, Ok(())).is_ok());
        for kind in [ErrorKind::PermissionDenied, ErrorKind::Unsupported] {
            assert!(allow_permission_refusal(path, Err(kind.into())).is_ok());
        }
        for kind in [
            ErrorKind::NotFound,
            ErrorKind::InvalidInput,
            ErrorKind::StorageFull,
        ] {
            let error = allow_permission_refusal(path, Err(kind.into())).unwrap_err();
            assert_eq!(error.kind(), kind);
        }
    }

    #[cfg(unix)]
    #[test]
    fn what_the_system_reports_is_recognized() {
        const EPERM: i32 = 1;
        let refused = io::Error::from_raw_os_error(EPERM);
        assert!(allow_permission_refusal(Path::new("a"), Err(refused)).is_ok());
    }
}
