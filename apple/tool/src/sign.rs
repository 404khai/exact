//! The code signer a host without Xcode signs a stamped iOS bundle with (`LLP 1242` D3).
//! It is opt-in, and an unset or unusable one is a refusal that names the variable.

use exact_apple_stamp::SdkTarget;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The signer a host without Apple's `codesign` signs with; `rcodesign` on `PATH` is the fallback.
pub const SIGNER_VARIABLE: &str = "EXACT_IOS_SIGNER";

/// A code signer this host can drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signer {
    /// Apple's `codesign`: `--sign -` is an ad hoc signature.
    Codesign(PathBuf),
    /// `rcodesign` from Apple Codesign: `sign` re-signs in place, nested bundles included.
    Rcodesign(PathBuf),
}

impl Signer {
    /// Apple's own signer, the one a macOS host already has.
    pub fn codesign() -> Self {
        Self::Codesign(PathBuf::from("/usr/bin/codesign"))
    }

    pub fn program(&self) -> &Path {
        match self {
            Self::Codesign(path) | Self::Rcodesign(path) => path,
        }
    }

    /// The invocation for one bundle. Entitlements reach the device build only, because the
    /// simulator reads them from the linker sections and a device file can stop a launch.
    pub fn command(&self, sdk: SdkTarget, bundle: &Path, entitlements: &Path) -> Command {
        let mut command = Command::new(self.program());
        match self {
            Self::Codesign(_) => {
                command.args(["--force", "--sign", "-"]);
                if sdk == SdkTarget::Device {
                    command.arg("--entitlements").arg(entitlements);
                }
            }
            Self::Rcodesign(_) => {
                command.arg("sign");
                if sdk == SdkTarget::Device {
                    command.arg("--entitlements-xml-file").arg(entitlements);
                }
            }
        }
        command.arg(bundle);
        command
    }
}

/// The signer a stamped iOS build uses on this host, if it signs one at all.
pub fn for_stamp(
    macos: bool,
    unsigned: bool,
    configured: Option<OsString>,
    path: Option<&OsStr>,
) -> Result<Option<Signer>, String> {
    if unsigned {
        return Ok(None);
    }
    if macos {
        return Ok(Some(Signer::codesign()));
    }
    resolve(configured, path).map(Some)
}

/// `for_stamp` for this process's environment.
pub fn configured_for_stamp(unsigned: bool) -> Result<Option<Signer>, String> {
    for_stamp(
        cfg!(target_os = "macos"),
        unsigned,
        std::env::var_os(SIGNER_VARIABLE),
        std::env::var_os("PATH").as_deref(),
    )
}

pub fn resolve(configured: Option<OsString>, path: Option<&OsStr>) -> Result<Signer, String> {
    if let Some(value) = configured.filter(|value| !value.is_empty()) {
        let program = PathBuf::from(value);
        if !program.is_file() {
            return Err(format!(
                "{SIGNER_VARIABLE} points at {}, which is not a file",
                program.display()
            ));
        }
        return Ok(named(program));
    }
    if let Some(rcodesign) = search_path("rcodesign", path) {
        return Ok(Signer::Rcodesign(rcodesign));
    }
    Err(format!(
        "{SIGNER_VARIABLE} is unset and no rcodesign is on PATH; set it to an rcodesign executable, or pass `--unsigned`"
    ))
}

fn named(program: PathBuf) -> Signer {
    let name = program
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    if name.contains("rcodesign") {
        Signer::Rcodesign(program)
    } else {
        Signer::Codesign(program)
    }
}

fn search_path(program: &str, path: Option<&OsStr>) -> Option<PathBuf> {
    std::env::split_paths(path?)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}
