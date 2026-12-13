use super::{differs, refuse, unread, BTreeMap, Complete, Path, Result, Stamp, ENTRY};
use crate::local::{directory, CWD};
use exact_filesystem::Directory;

pub(super) fn read_marker(root: &Path) -> Result<Option<Complete>> {
    let dir =
        Directory(directory(CWD, root).map_err(|_| refuse("toolchain.incomplete-cache", ENTRY))?);
    let bytes = dir
        .read_bounded(".complete.json", 8 * 1024 * 1024 - 1)
        .map_err(|_| {
            refuse(
                "toolchain.incomplete-cache",
                ".complete.json is not a regular file that can be read",
            )
        })?;
    Ok(serde_json::from_slice(&bytes).ok())
}

pub(super) fn stamps(root: &Path, _: &Path, files: &mut BTreeMap<String, Stamp>) -> Result<()> {
    let dir = Directory(directory(CWD, root).map_err(|e| unread(root, e.reason))?);
    visit(&dir, "", files)
}

fn visit(dir: &Directory, prefix: &str, files: &mut BTreeMap<String, Stamp>) -> Result<()> {
    let at = if prefix.is_empty() { "." } else { prefix };
    for leaf in dir.names().map_err(|e| unread(Path::new(at), e))? {
        let name = format!("{prefix}{leaf}");
        if name == ".complete.json" {
            continue;
        }
        let failed = |e| unread(Path::new(&name), e);
        let (kind, write, change) = dir.kind_with_times(&leaf).map_err(failed)?;
        if kind.directory {
            let child = dir.child(&leaf, false).map_err(failed)?;
            visit(&child, &format!("{name}/"), files)?;
        } else if kind.regular {
            let executable = Path::new(&leaf)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
            let (device, inode) = kind.identity;
            files.insert(
                name,
                Stamp {
                    bytes: kind.len,
                    mode: if executable { 0o111 } else { 0 },
                    modified: timestamp(write),
                    changed: timestamp(change),
                    device,
                    inode,
                },
            );
        } else {
            return Err(differs(&name, "is a link or special file"));
        }
    }
    Ok(())
}

fn timestamp(ticks: i64) -> (i64, i64) {
    // Convert the Windows epoch to the seconds and nanoseconds used by the marker.
    (
        ticks.div_euclid(10_000_000) - 11_644_473_600,
        ticks.rem_euclid(10_000_000) * 100,
    )
}

#[cfg(test)]
#[path = "cache_windows_tests.rs"]
mod tests;
