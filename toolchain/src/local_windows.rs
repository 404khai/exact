use super::{io, refuse, File, Metadata, NotFound, Path, Result};
use exact_filesystem::Directory;
use std::io as stdio;

pub struct WorkingDirectory;
pub const CWD: WorkingDirectory = WorkingDirectory;

pub trait Parent {
    fn held(&self) -> Option<&File>;
}

impl Parent for WorkingDirectory {
    fn held(&self) -> Option<&File> {
        None
    }
}

impl Parent for &File {
    fn held(&self) -> Option<&File> {
        Some(self)
    }
}

fn text(path: &Path) -> stdio::Result<&str> {
    path.to_str()
        .ok_or_else(|| exact_filesystem::refuse("non-Unicode path"))
}

fn root(path: &Path) -> stdio::Result<Directory> {
    if path.is_absolute() {
        return Directory::root(text(path)?, false);
    }
    if path.has_root()
        || matches!(
            path.components().next(),
            Some(std::path::Component::Prefix(_))
        )
    {
        return Err(exact_filesystem::refuse(
            "use an absolute drive path or a relative path",
        ));
    }
    Directory::root(text(&std::env::current_dir()?.join(path))?, false)
}

pub fn directory(parent: impl Parent, name: &Path) -> Result<File> {
    let open = || match parent.held() {
        Some(held) => Directory(held.try_clone()?).child(text(name)?, false),
        None => root(name),
    };
    open()
        .map(|dir| dir.0)
        .map_err(|e| refuse("toolchain.origin-invalid", e))
}

pub(super) fn open_optional(
    parent: impl Parent,
    relative: &Path,
    unavailable: &'static str,
    invalid: &'static str,
) -> Result<Option<(File, Metadata)>> {
    let cwd;
    let held = match parent.held() {
        Some(file) => file,
        None => {
            cwd = root(Path::new(".")).map_err(|e| refuse(unavailable, e))?;
            &cwd.0
        }
    };
    match exact_filesystem::open_confined(held, relative) {
        Ok(file) => {
            let metadata = file.metadata().map_err(|e| refuse(unavailable, e))?;
            Ok(Some((file, metadata)))
        }
        Err(e) if e.kind() == NotFound => Ok(None),
        Err(e) if e.raw_os_error().is_none() || e.kind() == stdio::ErrorKind::NotADirectory => {
            Err(refuse(invalid, e))
        }
        Err(e) => Err(refuse(unavailable, e)),
    }
}

pub(crate) fn regular(
    parent: impl Parent,
    path: &Path,
    unavailable: &'static str,
    invalid: &'static str,
) -> Result<(File, Metadata)> {
    if parent.held().is_none() && path.is_absolute() {
        let dir = path
            .parent()
            .ok_or_else(|| refuse(invalid, "expected a file"))?;
        let leaf = path
            .file_name()
            .ok_or_else(|| refuse(invalid, "expected a file"))?;
        let held = root(dir).map_err(|e| refuse(unavailable, e))?;
        return super::open_confined(&held.0, Path::new(leaf), unavailable, invalid);
    }
    super::open_confined(parent, path, unavailable, invalid)
}

pub(super) fn identity(path: &Path) -> Result<Option<(u64, u64)>> {
    match root(path) {
        Ok(dir) => exact_filesystem::identity(&dir.0).map(Some).map_err(io),
        Err(e) if e.kind() == NotFound => Ok(None),
        Err(e) => Err(io(e)),
    }
}

pub(super) fn entered(path: &Path) -> Result<Vec<(u64, u64)>> {
    let mut ancestors = path.ancestors().collect::<Vec<_>>();
    let mut dir = root(ancestors.pop().ok_or_else(|| io("expected a drive root"))?).map_err(io)?;
    let mut seen = vec![exact_filesystem::identity(&dir.0).map_err(io)?];
    for part in ancestors.into_iter().rev() {
        let leaf = part
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| io("invalid directory name"))?;
        match dir.child(leaf, false) {
            Ok(child) => dir = child,
            Err(e) if e.kind() == NotFound => break,
            Err(e) => return Err(io(e)),
        }
        seen.push(exact_filesystem::identity(&dir.0).map_err(io)?);
    }
    Ok(seen)
}
