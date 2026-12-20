//! Embeds the commit this library is built from, which
//! `VoxelEngine.get_version_git_hash` gives. The hash is never empty: a
//! build from sources no repository holds embeds `not-a-git-checkout`, and
//! a checkout whose git fails to name a commit warns and embeds it too.
//! The build runs again when the commit moves: what is watched are the
//! files of the two directories git names for the checkout, its git
//! directory and the one its refs are shared with, a worktree's included,
//! whose `.git` is a file naming a git directory elsewhere.

#[path = "src/build_git.rs"]
mod build_git;

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // The build script runs in the package directory, `rust/voxel-gdext`;
    // the checkout around it is the parent of its parent.
    let repo_root = Path::new("../..");
    let hash = head_commit();
    // The hash is what git answers with, so the watch follows the
    // directories git names, whatever the layout: a worktree, a `GIT_DIR`
    // in the environment, a repository nested in another. That git fails
    // to name a commit is not that it fails to name them: a checkout
    // without a commit yet has both.
    let watched = git_directories().map_or_else(Vec::new, |(git_dir, common_dir)| {
        build_git::watched_paths(&git_dir, &common_dir)
    });
    for path in &watched {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    // The commit named comes from the repository `GIT_DIR` names, when the
    // environment names one.
    println!("cargo:rerun-if-env-changed=GIT_DIR");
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
/// layout of the checkout: git follows a worktree's `.git` file itself, and
/// answers for symrefs, packed refs and the reftable backend. `None` when
/// git is missing, refuses, or names nothing.
fn head_commit() -> Option<String> {
    let output = git(&["rev-parse", "HEAD"])?;
    let hash = output.trim();
    (!hash.is_empty()).then(|| hash.to_string())
}

/// The git directory of the checkout the package is in and the one its refs
/// are shared with, both absolute, as git names them: the same git that
/// names the commit, so the two cannot speak of two repositories. `None`
/// when git is missing or refuses.
fn git_directories() -> Option<(PathBuf, PathBuf)> {
    if let Some((git_dir, common_dir)) = git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-dir",
        "--git-common-dir",
    ])
    .and_then(|answer| build_git::directories(&answer))
    {
        return Some((git_dir, common_dir));
    }
    // A git older than 2.31 has no `--path-format`: its common directory
    // comes relative, or absolute as a worktree gives it. Of a relative one
    // only this much is sure, that it is the git directory's own when the
    // two are one, as they are in a plain checkout.
    let answer = git(&["rev-parse", "--absolute-git-dir", "--git-common-dir"])?;
    if let Some(directories) = build_git::directories(&answer) {
        return Some(directories);
    }
    let git_dir = PathBuf::from(answer.lines().next()?.trim());
    git_dir.is_absolute().then(|| (git_dir.clone(), git_dir))
}

/// What git prints for `arguments` on success, `None` when it cannot run or
/// fails.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}
