//! Asks GitHub for the latest release. The only code that uses the network.

use crate::{PlatformError, Result};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};
use std::process::Command;

/// Where `<repository>/releases/latest` leads: the page of the latest release,
/// or the empty list of releases. Blocks for up to ten seconds.
///
/// Uses the `curl` of macOS, so that rustCast needs no HTTP or JSON code, and
/// sends nothing but the request itself.
pub fn latest_release(repository: &str) -> Result<String> {
    let output = Command::new("/usr/bin/curl")
        // `--disable` ignores the user's own curl settings; it must be first.
        .args(["--disable", "--silent", "--show-error", "--fail", "--head"])
        .args(["--proto", "=https", "--max-time", "10", "--output", "/dev/null"])
        .args(["--write-out", "%{redirect_url}"])
        .arg(format!("{repository}/releases/latest"))
        .output()
        .map_err(|error| PlatformError::UpdateCheckFailed(error.to_string()))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(PlatformError::UpdateCheckFailed(reason));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Opens a page in the default browser.
pub fn open_page(link: &str) -> Result<()> {
    let opened = NSURL::URLWithString(&NSString::from_str(link))
        .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    if opened { Ok(()) } else { Err(PlatformError::LaunchFailed(link.into())) }
}
