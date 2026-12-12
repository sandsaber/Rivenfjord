//! Embeds the commit this library is built from, which
//! `VoxelEngine.get_version_git_hash` gives.

use std::path::Path;
use std::process::Command;

fn main() {
    // Built again when the commit moves: the file `HEAD` is, and the one it
    // names when it names a branch.
    for file in ["../../.git/HEAD", "../../.git/packed-refs"] {
        println!("cargo:rerun-if-changed={file}");
    }
    if let Some(reference) = head_reference() {
        println!("cargo:rerun-if-changed=../../.git/{reference}");
    }
    let hash = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default();
    println!("cargo:rustc-env=VOXEL_GIT_HASH={hash}");
}

/// The path `HEAD` names, when it names a branch.
fn head_reference() -> Option<String> {
    let head = std::fs::read_to_string(Path::new("../../.git/HEAD")).ok()?;
    let reference = head.trim().strip_prefix("ref: ")?;
    (!reference.is_empty()).then(|| reference.to_string())
}
