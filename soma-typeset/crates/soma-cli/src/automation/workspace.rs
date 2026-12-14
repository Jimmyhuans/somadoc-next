//! Capability-scoped filesystem policy for untrusted automation paths.
//!
//! Root paths are trusted launch-time configuration. Request paths are always
//! untrusted, forward-slash relative paths resolved beneath the root, or
//! absolute paths whose text lies beneath it. Parent traversal, alternate
//! separators, Windows prefixes and empty components are rejected before I/O;
//! symlinks cannot escape the root because every resolved path is
//! canonicalised and checked against the canonical root.
//!
//! The local CLI's own subcommands use [`AuthorizedWorkspace::trusted_local`],
//! which performs no scope check. Automation launched with `--automation-*`
//! roots uses [`AuthorizedWorkspace::new`], where an omitted authority fails
//! closed.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::automation::{bad, AutomationError, Result};

const DENIED: &str = "automation filesystem access is not granted";

/// Separate directory authority for automation reads and writes.
#[derive(Clone, Debug)]
pub struct AuthorizedWorkspace {
    read_root: Option<PathBuf>,
    write_root: Option<PathBuf>,
    trusted: bool,
}

impl AuthorizedWorkspace {
    /// Open the configured roots. Either authority may be omitted; omitted
    /// authority fails closed for that operation.
    pub fn new(read_root: Option<&Path>, write_root: Option<&Path>) -> Result<Self> {
        let read_root = match read_root {
            Some(path) => Some(canonical_root(path, "read")?),
            None => None,
        };
        let write_root = match write_root {
            Some(path) => Some(canonical_root(path, "write")?),
            None => None,
        };
        Ok(Self {
            read_root,
            write_root,
            trusted: false,
        })
    }

    /// The trusted local CLI: no scope check, paths used as given.
    pub fn trusted_local() -> Self {
        Self {
            read_root: None,
            write_root: None,
            trusted: true,
        }
    }

    pub fn is_trusted(&self) -> bool {
        self.trusted
    }

    /// The canonical read root, when scoped. Used to confine image reads.
    pub fn read_root(&self) -> Option<&Path> {
        self.read_root.as_deref()
    }

    /// Resolve one path for reading: canonical, an existing regular file, and
    /// beneath the read root when scoped.
    pub fn resolve_read(&self, raw: &str) -> Result<PathBuf> {
        if raw.is_empty() {
            return Err(path_error(raw, "path is empty"));
        }
        if self.trusted {
            return Ok(PathBuf::from(raw));
        }
        let root = self
            .read_root
            .as_ref()
            .ok_or_else(|| bad(format!("{DENIED}: read authority is absent")))?;
        let relative = request_relative(raw, root)?;
        let candidate = root.join(&relative);
        let canonical = std::fs::canonicalize(&candidate).map_err(|error| {
            AutomationError::Io(format!("automation read `{raw}` failed: {error}"))
        })?;
        if !canonical.starts_with(root) {
            return Err(path_error(raw, "path escapes the automation read root"));
        }
        let metadata = std::fs::metadata(&canonical).map_err(|error| {
            AutomationError::Io(format!("automation read `{raw}` failed: {error}"))
        })?;
        if !metadata.is_file() {
            return Err(bad(format!(
                "automation read path is not a regular file: `{raw}`"
            )));
        }
        Ok(canonical)
    }

    /// Read one regular file beneath the read root.
    pub fn read(&self, raw: &str) -> Result<Vec<u8>> {
        let path = self.resolve_read(raw)?;
        std::fs::read(&path).map_err(|error| {
            AutomationError::Io(format!("automation read `{raw}` failed: {error}"))
        })
    }

    /// Resolve one path for writing. The parent directory must already exist
    /// and lie beneath the write root; an existing target must not be a symlink
    /// that escapes the root.
    pub fn resolve_write(&self, raw: &str) -> Result<PathBuf> {
        if raw.is_empty() {
            return Err(path_error(raw, "path is empty"));
        }
        if self.trusted {
            return Ok(PathBuf::from(raw));
        }
        let root = self
            .write_root
            .as_ref()
            .ok_or_else(|| bad(format!("{DENIED}: write authority is absent")))?;
        let relative = request_relative(raw, root)?;
        let leaf = relative
            .file_name()
            .ok_or_else(|| path_error(raw, "path has no file name"))?;
        let parent_relative = relative.parent().unwrap_or_else(|| Path::new(""));
        let parent = root.join(parent_relative);
        let parent_canonical = std::fs::canonicalize(&parent).map_err(|error| {
            AutomationError::Io(format!(
                "automation write parent for `{raw}` failed: {error}"
            ))
        })?;
        if !parent_canonical.starts_with(root) {
            return Err(path_error(raw, "path escapes the automation write root"));
        }
        let target = parent_canonical.join(leaf);
        if let Ok(metadata) = std::fs::symlink_metadata(&target) {
            if metadata.file_type().is_symlink() {
                let canonical = std::fs::canonicalize(&target).map_err(|error| {
                    AutomationError::Io(format!("automation write `{raw}` failed: {error}"))
                })?;
                if !canonical.starts_with(root) {
                    return Err(path_error(
                        raw,
                        "target symlink escapes the automation write root",
                    ));
                }
            } else if metadata.is_dir() {
                return Err(bad(format!(
                    "automation write target is a directory: `{raw}`"
                )));
            }
        }
        Ok(target)
    }

    /// Create or replace one file beneath the write root, crash-safely: the
    /// bytes go to a temporary file beside the target, which is synced and
    /// renamed over it. On failure the previous file is untouched.
    pub fn write(&self, raw: &str, bytes: &[u8]) -> Result<()> {
        let target = self.resolve_write(raw)?;
        atomic_write(&target, bytes)
    }
}

fn canonical_root(path: &Path, authority: &str) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(bad(format!("automation {authority} root is empty")));
    }
    let metadata = std::fs::metadata(path).map_err(|error| {
        AutomationError::Io(format!(
            "cannot open automation {authority} root `{}`: {error}",
            path.display()
        ))
    })?;
    if !metadata.is_dir() {
        return Err(bad(format!(
            "automation {authority} root `{}` is not a directory",
            path.display()
        )));
    }
    std::fs::canonicalize(path).map_err(|error| {
        AutomationError::Io(format!(
            "cannot resolve automation {authority} root `{}`: {error}",
            path.display()
        ))
    })
}

/// A request path relative to the root. Absolute paths are accepted only when
/// their text lies beneath the canonical root; the remainder still passes the
/// relative-path rules, so traversal can never slip through.
fn request_relative(raw: &str, root: &Path) -> Result<PathBuf> {
    if Path::new(raw).is_absolute() {
        let root_text = root
            .to_str()
            .ok_or_else(|| path_error(raw, "root path is not valid UTF-8"))?;
        let prefix = if root_text.ends_with('/') {
            root_text.to_string()
        } else {
            format!("{root_text}/")
        };
        return match raw.strip_prefix(&prefix) {
            Some(rest) => relative_path(rest),
            None => Err(path_error(
                raw,
                "absolute paths must be inside the automation root",
            )),
        };
    }
    relative_path(raw)
}

fn relative_path(raw: &str) -> Result<PathBuf> {
    if raw.is_empty() {
        return Err(path_error(raw, "path is empty"));
    }
    if raw.contains('\\') {
        return Err(path_error(
            raw,
            "alternate separators are not allowed; use `/`",
        ));
    }
    if raw.starts_with('/') {
        return Err(path_error(raw, "absolute paths are not allowed"));
    }
    if raw.contains(':') {
        return Err(path_error(
            raw,
            "drive, device and stream prefixes are not allowed",
        ));
    }
    for component in raw.split('/') {
        if component.is_empty() {
            return Err(path_error(raw, "empty path components are not allowed"));
        }
        if component == "." {
            return Err(path_error(raw, "`.` path components are not allowed"));
        }
        if component == ".." {
            return Err(path_error(raw, "parent traversal is not allowed"));
        }
        if component.ends_with('.') || component.ends_with(' ') {
            return Err(path_error(
                raw,
                "path components ending in a dot or space are not allowed",
            ));
        }
        if is_windows_device_name(component) {
            return Err(path_error(raw, "reserved device names are not allowed"));
        }
    }
    Ok(PathBuf::from(raw))
}

fn is_windows_device_name(component: &str) -> bool {
    let stem = component
        .split('.')
        .next()
        .unwrap_or(component)
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
        || stem
            .strip_prefix("LPT")
            .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
}

fn path_error(path: &str, reason: &str) -> AutomationError {
    AutomationError::BadRequest(format!("automation path rejected: {reason}: `{path}`"))
}

static TEMP_SERIAL: AtomicU64 = AtomicU64::new(0);

/// Write `bytes` to `target` through a temporary file in the same directory,
/// then rename over the target. The parent directory must already exist.
fn atomic_write(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let leaf = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            bad(format!(
                "write path has no UTF-8 file name: `{}`",
                target.display()
            ))
        })?;
    let serial = TEMP_SERIAL.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(".{leaf}.tmp-{}-{serial}", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, target)
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(AutomationError::Io(format!(
            "automation write `{}` failed: {error}",
            target.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_reject_traversal_prefixes_and_empty_components() {
        for bad in [
            "",
            "../x",
            "a/../b",
            "a//b",
            "/etc/passwd",
            "C:/x",
            "a\\b",
            "a/./b",
            "dir/",
            "con",
        ] {
            assert!(relative_path(bad).is_err(), "{bad:?} should be rejected");
        }
        assert_eq!(relative_path("a/b.md").unwrap(), PathBuf::from("a/b.md"));
        assert_eq!(relative_path("说明.md").unwrap(), PathBuf::from("说明.md"));
    }

    #[test]
    fn scoped_workspace_confines_reads_and_refuses_traversal() {
        let root = std::env::temp_dir().join(format!("soma-workspace-{}-a", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("doc.md"), b"# t\n").unwrap();
        let workspace = AuthorizedWorkspace::new(Some(&root), Some(&root)).unwrap();
        assert!(workspace.read("doc.md").is_ok());
        assert!(workspace.read("../doc.md").is_err());
        assert!(workspace.read("/etc/passwd").is_err());
        assert!(workspace.read("missing.md").is_err());
        assert!(workspace.write("../out.html", b"x").is_err());
        assert!(workspace.write("out.html", b"x").is_ok());
        assert_eq!(std::fs::read(root.join("out.html")).unwrap(), b"x");
        // An absolute path beneath the root is accepted.
        let absolute = root.join("doc.md");
        assert!(workspace.read(absolute.to_str().unwrap()).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scoped_workspace_without_authority_fails_closed() {
        let workspace = AuthorizedWorkspace::new(None, None).unwrap();
        assert!(workspace.read("doc.md").is_err());
        assert!(workspace.write("out.html", b"x").is_err());
    }

    #[test]
    fn write_requires_an_existing_parent() {
        let root = std::env::temp_dir().join(format!("soma-workspace-{}-b", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let workspace = AuthorizedWorkspace::new(None, Some(&root)).unwrap();
        assert!(workspace.write("missing/out.html", b"x").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
