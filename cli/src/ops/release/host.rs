//! The iOS SDK, Swift compiler and code signer a host without Xcode must be given
//! (`LLP 1209.002` D1, `LLP 1242` D3). Each is opt-in, and an unset or unusable one is a
//! refusal that names it.

use exact_apple_stamp::SdkTarget;
use exact_diag::{ids, Applicability, Diagnostic, Fix};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The directory holding the iOS SDK a host without Xcode compiles against.
pub const SDK_VARIABLE: &str = "EXACT_IOS_SDK_PATH";
/// The Swift compiler the same host compiles local modules with.
pub const SWIFT_VARIABLE: &str = "EXACT_IOS_SWIFT";
/// The code signer; `rcodesign` on `PATH` is the fallback when `codesign` is absent.
pub const SIGNER_VARIABLE: &str = "EXACT_IOS_SIGNER";

/// A code signer this host can drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Signer {
    /// Apple's `codesign`: `--sign -` is an ad hoc signature.
    Codesign(PathBuf),
    /// `rcodesign` from Apple Codesign: `sign` re-signs in place, nested bundles included.
    Rcodesign(PathBuf),
}

impl Signer {
    pub(super) fn program(&self) -> &Path {
        match self {
            Self::Codesign(path) | Self::Rcodesign(path) => path,
        }
    }
}

/// What this host brings to a signed iOS build. `None` on a field means the platform's own tool.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Host {
    pub sdk: Option<PathBuf>,
    pub swift: Option<PathBuf>,
    pub signer: Option<Signer>,
}

/// Decides what a signed iOS build needs from this host and refuses with the absent piece.
/// A native macOS host keeps Xcode, its `codesign` and `/usr/bin/ditto`; every other host
/// must be configured, and an `.ipa` needs `ditto`, which only macOS has.
pub(super) fn decide(
    native: bool,
    module_link: bool,
    archive: bool,
    unsigned: bool,
    sdk: Result<PathBuf, String>,
    swift: Result<PathBuf, String>,
    signer: Result<Signer, String>,
) -> Result<Host, Diagnostic> {
    if native {
        return Ok(Host {
            sdk: None,
            swift: None,
            signer: (!unsigned).then(native_signer),
        });
    }
    if archive {
        return Err(host_unavailable(
            "/usr/bin/ditto assembles an AppDrop `.ipa`, and this host has no ditto; build the device bundle on macOS or pass a development profile".to_string(),
        ));
    }
    let mut host = Host::default();
    if module_link {
        host.sdk = Some(sdk.map_err(host_unavailable)?);
        host.swift = Some(swift.map_err(host_unavailable)?);
    }
    if !unsigned {
        host.signer = Some(signer.map_err(signing_unavailable_reason)?);
    }
    Ok(host)
}

/// The tools `decide` sees on this machine.
pub(super) fn resolved() -> (
    Result<PathBuf, String>,
    Result<PathBuf, String>,
    Result<Signer, String>,
) {
    (ios_sdk_path(), ios_swift(), ios_signer())
}

/// Apple's signer, the one a macOS host already has.
pub(super) fn native_signer() -> Signer {
    Signer::Codesign(PathBuf::from("/usr/bin/codesign"))
}

/// The SDK a cross-compiling host was given, or the reason there is none.
pub(super) fn ios_sdk_path() -> Result<PathBuf, String> {
    resolve_ios_sdk(std::env::var_os(SDK_VARIABLE))
}

pub(super) fn resolve_ios_sdk(configured: Option<OsString>) -> Result<PathBuf, String> {
    let Some(value) = configured.filter(|value| !value.is_empty()) else {
        return Err(format!(
            "{SDK_VARIABLE} is unset; set it to the iPhoneOS SDK directory a host without Xcode compiles against"
        ));
    };
    let path = PathBuf::from(value);
    if !path.is_dir() {
        return Err(format!(
            "{SDK_VARIABLE} points at {}, which is not a directory",
            path.display()
        ));
    }
    if !holds_sdk(&path, 2) {
        return Err(format!(
            "{SDK_VARIABLE} points at {}, which holds no SDKSettings.json; point it at the `.sdk` directory or at the bundle that contains one",
            path.display()
        ));
    }
    Ok(path)
}

/// An SDK is a directory holding `SDKSettings.json`, or a bundle holding one a level or two down.
fn holds_sdk(path: &Path, depth: u8) -> bool {
    if path.join("SDKSettings.json").is_file() || path.join("SDKSettings.plist").is_file() {
        return true;
    }
    if depth == 0 {
        return false;
    }
    path.read_dir()
        .map(|entries| {
            entries
                .flatten()
                .any(|entry| entry.path().is_dir() && holds_sdk(&entry.path(), depth - 1))
        })
        .unwrap_or(false)
}

/// The Swift compiler a cross-compiling host was given, or the reason there is none.
pub(super) fn ios_swift() -> Result<PathBuf, String> {
    resolve_swift(
        std::env::var_os(SWIFT_VARIABLE),
        std::env::var_os("PATH").as_deref(),
    )
}

pub(super) fn resolve_swift(
    configured: Option<OsString>,
    path: Option<&OsStr>,
) -> Result<PathBuf, String> {
    if let Some(value) = configured.filter(|value| !value.is_empty()) {
        let swift = PathBuf::from(value);
        if !swift.is_file() {
            return Err(format!(
                "{SWIFT_VARIABLE} points at {}, which is not a file",
                swift.display()
            ));
        }
        return Ok(swift);
    }
    if let Some(swift) = search_path("swiftc", path) {
        return Ok(swift);
    }
    Err(format!(
        "{SWIFT_VARIABLE} is unset and no swiftc is on PATH; set it to a Swift compiler that targets Apple platforms"
    ))
}

/// The signer this host signs a stamped bundle with, or the reason there is none.
pub(super) fn ios_signer() -> Result<Signer, String> {
    resolve_signer(
        std::env::var_os(SIGNER_VARIABLE),
        std::env::var_os("PATH").as_deref(),
    )
}

pub(super) fn resolve_signer(
    configured: Option<OsString>,
    path: Option<&OsStr>,
) -> Result<Signer, String> {
    if let Some(value) = configured.filter(|value| !value.is_empty()) {
        let program = PathBuf::from(value);
        if !program.is_file() {
            return Err(format!(
                "{SIGNER_VARIABLE} points at {}, which is not a file",
                program.display()
            ));
        }
        return Ok(named_signer(program));
    }
    let codesign = Path::new("/usr/bin/codesign");
    if codesign.is_file() {
        return Ok(Signer::Codesign(codesign.to_path_buf()));
    }
    if let Some(rcodesign) = search_path("rcodesign", path) {
        return Ok(Signer::Rcodesign(rcodesign));
    }
    Err(format!(
        "{SIGNER_VARIABLE} is unset, no rcodesign is on PATH, and an Apple codesign is not on this host; set it to an rcodesign executable"
    ))
}

fn named_signer(program: PathBuf) -> Signer {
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

/// The signer invocation for one bundle: entitlements reach the device build only, because the
/// simulator reads them from the linker sections and a device entitlement file can stop a launch.
pub(super) fn signer_command(
    signer: &Signer,
    sdk: SdkTarget,
    bundle: &Path,
    entitlements: &Path,
) -> Command {
    let mut command = Command::new(signer.program());
    match signer {
        Signer::Codesign(_) => {
            command.args(["--force", "--sign", "-"]);
            if sdk == SdkTarget::Device {
                command.arg("--entitlements").arg(entitlements);
            }
        }
        Signer::Rcodesign(_) => {
            command.arg("sign");
            if sdk == SdkTarget::Device {
                command.arg("--entitlements-xml-file").arg(entitlements);
            }
        }
    }
    command.arg(bundle);
    command
}

fn host_unavailable(reason: String) -> Diagnostic {
    Diagnostic::new(ids::BUILD_HOST_UNAVAILABLE, reason).fix(Fix::command(
        "Check build prerequisites on this host",
        Applicability::PossiblyWrong,
        ["exact", "setup", "--check", "--json"],
    ))
}

fn signing_unavailable_reason(reason: String) -> Diagnostic {
    Diagnostic::new(ids::BUILD_SIGNING_UNAVAILABLE, reason)
        .lost("No iOS app bundle was produced.")
        .fix(Fix::command(
            "Stamp an unsigned development .app bundle",
            Applicability::PossiblyWrong,
            ["exact", "build", "ios", "--unsigned"],
        ))
}
