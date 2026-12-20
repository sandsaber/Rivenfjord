//! Embeds the commit this library is built from, which
//! `VoxelEngine.get_version_git_hash` gives. The hash is never empty: a
//! build from sources no repository holds embeds `not-a-git-checkout`, and
//! a checkout whose git fails to name a commit warns and embeds it too.
//! The build runs again when the commit moves: what is watched are the
//! files of the git directory the checkout stands on, a worktree's
//! included, whose `.git` is a file naming a git directory elsewhere.

#[path = "src/build_git.rs"]
mod build_git;

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // The build script runs in the package directory, `rust/voxel-gdext`;
    // the checkout around it is the parent of its parent.
    let repo_root = Path::new("../..");
    let hash = head_commit();
    let mut watched = build_git::watched_paths(repo_root);
    if watched.is_empty() {
        // No `.git` beside the sources, yet git named a commit: the tree is
        // a checkout git sees another way (`GIT_DIR` set, or a layout the
        // files around the sources do not show). Watch what git itself
        // names, so the hash still follows the commit.
        watched = watched_from_git(hash.is_some());
    }
    for path in watched {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let hash = match hash {
        Some(hash) => hash,
        // A checkout whose git is broken is told apart from a source
        // archive by the `.git` the sources stand on; an archive stays
        // silent, a broken checkout does not.
        None if repo_root.join(".git").exists() => {
            println!(
                "cargo:warning=voxel-gdext: git named no commit for this checkout, \
                 the library reports `{}` as its git hash",
                build_git::NOT_A_GIT_CHECKOUT
            );
            build_git::NOT_A_GIT_CHECKOUT.to_string()
        }
        None => build_git::NOT_A_GIT_CHECKOUT.to_string(),
    };
    println!("cargo:rustc-env=VOXEL_GIT_HASH={hash}");
}

/// The commit git names for the tree around the package, whatever the
/// layout of the checkout: git follows a worktree's `.git` file itself,
/// and answers for symrefs, packed refs and the reftable backend, which
/// the build script would otherwise re-derive. `None` when git is missing,
/// refuses, or names nothing.
fn head_commit() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let hash = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!hash.is_empty()).then_some(hash)
}

/// What git itself watches, when git works and the files beside the sources
/// name no checkout. Absolute, so the paths keep meaning what they meant
/// whatever directory a later build runs in.
fn watched_from_git(git_works: bool) -> Vec<PathBuf> {
    if !git_works {
        return Vec::new();
    }
    let Ok(output) = Command::new("git")
        .args(["rev-parse", "--absolute-git-dir"])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let dir = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    [
        dir.join("HEAD"),
        dir.join("packed-refs"),
        dir.join("reftable"),
    ]
    .into_iter()
    .filter(|path| path.exists())
    .collect()
}
