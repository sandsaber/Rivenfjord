//! What the build script of the extension needs to know about the git
//! checkout it builds from. `build.rs` pulls this file in with `#[path]`
//! and compiles it into the build script; `lib.rs` pulls it in again under
//! `#[cfg(test)]`, so the parsing and the derivation of the watched paths
//! are unit-tested by `cargo test`.

use std::fs;
use std::path::{Path, PathBuf};

/// What `VoxelEngine.get_version_git_hash` reports when the library was
/// built from sources no git can name a commit of: a source archive, or a
/// checkout whose git is broken. Never an empty string.
pub const NOT_A_GIT_CHECKOUT: &str = "not-a-git-checkout";

/// The path a `.git` pointer file names: `gitdir: /path/.git/worktrees/x`.
pub fn pointer_target(content: &str) -> Option<&str> {
    let target = content.trim().strip_prefix("gitdir:")?.trim();
    (!target.is_empty()).then_some(target)
}

/// The reference a `HEAD` file names, when it names one: `ref: refs/heads/master`.
pub fn head_reference(content: &str) -> Option<&str> {
    let reference = content.trim().strip_prefix("ref:")?.trim();
    (!reference.is_empty()).then_some(reference)
}

/// `base` joined with `target`; an absolute target is taken as it is. The
/// `.` and `..` of the result are resolved lexically, so the same directory
/// reached two ways is the same path: equal paths deduplicate, and what is
/// watched reads as the file it is. The filesystem is not asked, so a path
/// through a link is written as it reads, which cargo stats as it is.
pub fn resolve_target(base: &Path, target: &str) -> PathBuf {
    let target = Path::new(target);
    let joined = if target.is_absolute() {
        target.to_path_buf()
    } else {
        base.join(target)
    };
    normalize(joined)
}

/// The path with `.` and `..` worked out lexically. A `..` past the start
/// of a relative path stays, for a path that was relative to begin with.
fn normalize(path: PathBuf) -> PathBuf {
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if parts.pop().is_none() {
                    parts.push(component.as_os_str().to_os_string());
                }
            }
            component => parts.push(component.as_os_str().to_os_string()),
        }
    }
    parts.into_iter().collect()
}

/// The files and directories whose changes mean the commit this checkout
/// holds has moved, derived from the `.git` of `repo_root`. A worktree
/// keeps a `.git` file naming its git directory, whose `commondir` names
/// the directory its refs are shared with; both directories' `HEAD`, both
/// `packed-refs`, a `reftable` directory of either, and the reference each
/// `HEAD` names, read in both directories: the branch a worktree checks out
/// is written beside the shared refs, so its file only one of the two
/// candidates holds. A path that does not exist is left out: cargo finds a
/// watched path missing on every build and runs the script again for it,
/// and a path that appears later is taken up the next time the script runs
/// for one of the paths it watches.
pub fn watched_paths(repo_root: &Path) -> Vec<PathBuf> {
    let Some((git_dir, common_dir)) = git_and_common_dirs(&repo_root.join(".git")) else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    for dir in [&git_dir, &common_dir] {
        paths.push(dir.join("HEAD"));
        paths.push(dir.join("packed-refs"));
        paths.push(dir.join("reftable"));
    }
    for dir in [&git_dir, &common_dir] {
        if let Ok(head) = fs::read_to_string(dir.join("HEAD")) {
            if let Some(reference) = head_reference(&head) {
                paths.push(resolve_target(&git_dir, reference));
                paths.push(resolve_target(&common_dir, reference));
            }
        }
    }
    let mut unique: Vec<PathBuf> = Vec::with_capacity(paths.len());
    for path in paths {
        if path.exists() && !unique.contains(&path) {
            unique.push(path);
        }
    }
    unique
}

/// The git directory the checkout's `.git` stands for, and the one its refs
/// are shared with, when there is a checkout. A `.git` directory is both;
/// a `.git` file names the git directory, which a `commondir` file may
/// point away from, its path relative to the git directory.
fn git_and_common_dirs(dot_git: &Path) -> Option<(PathBuf, PathBuf)> {
    if dot_git.is_dir() {
        let dir = dot_git.to_path_buf();
        return Some((dir.clone(), dir));
    }
    let pointer = fs::read_to_string(dot_git).ok()?;
    let git_dir = resolve_target(dot_git.parent()?, pointer_target(&pointer)?);
    // A `commondir` file holds the bare path of the shared directory, not a
    // `gitdir:` line, relative to the git directory.
    let common_dir = match fs::read_to_string(git_dir.join("commondir")) {
        Ok(content) => {
            let target = content.trim();
            if target.is_empty() {
                git_dir.clone()
            } else {
                resolve_target(&git_dir, target)
            }
        }
        Err(_) => git_dir.clone(),
    };
    Some((git_dir, common_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn fixture_root(tag: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "voxel-build-git-test-{}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed),
            tag
        ));
        fs::create_dir_all(&root).expect("fixture root is created");
        root
    }

    fn drop_fixture(root: &Path) {
        fs::remove_dir_all(root).expect("fixture root is removed");
    }

    #[test]
    fn the_marker_is_neither_empty_nor_a_hash() {
        // The smoke test reads a hash of 40 hex digits off the engine and
        // refuses this marker; the marker must stay distinguishable from
        // one.
        assert!(!NOT_A_GIT_CHECKOUT.is_empty());
        assert_ne!(NOT_A_GIT_CHECKOUT.len(), 40);
    }

    #[test]
    fn a_pointer_file_names_its_target_after_the_colon() {
        assert_eq!(
            pointer_target("gitdir: /repo/.git/worktrees/wt\n"),
            Some("/repo/.git/worktrees/wt")
        );
        assert_eq!(
            pointer_target("gitdir:../elsewhere\n"),
            Some("../elsewhere")
        );
        assert_eq!(pointer_target(""), None);
        assert_eq!(pointer_target("something else"), None);
        assert_eq!(pointer_target("gitdir:   \n"), None);
    }

    #[test]
    fn a_head_file_names_its_reference_after_ref() {
        assert_eq!(
            head_reference("ref: refs/heads/master\n"),
            Some("refs/heads/master")
        );
        assert_eq!(head_reference("0123456789abcdef\n"), None);
        assert_eq!(head_reference("ref:\n"), None);
    }

    #[test]
    fn an_absolute_target_is_taken_as_it_is_and_a_relative_one_joins() {
        assert_eq!(
            resolve_target(Path::new("/base"), "/abs/path"),
            PathBuf::from("/abs/path")
        );
        assert_eq!(
            resolve_target(Path::new("/base"), "rel/path"),
            PathBuf::from("/base/rel/path")
        );
    }

    #[test]
    fn a_plain_checkout_watches_its_own_git_directory() {
        let root = fixture_root("plain");
        fs::create_dir_all(root.join(".git/refs/heads")).unwrap();
        fs::create_dir_all(root.join(".git/reftable")).unwrap();
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/master\n").unwrap();
        fs::write(root.join(".git/refs/heads/master"), "").unwrap();
        let watched = watched_paths(&root);
        assert_eq!(
            watched,
            vec![
                // What is not there is left out: the fixture makes no
                // packed-refs, and cargo would find it missing on every
                // build and run the script again for it.
                root.join(".git/HEAD"),
                root.join(".git/reftable"),
                root.join(".git/refs/heads/master"),
            ]
        );
        drop_fixture(&root);
    }

    #[test]
    fn a_worktree_watches_its_git_directory_and_the_common_one() {
        let root = fixture_root("worktree");
        let git_dir = root.join("main/.git/worktrees/wt");
        let common_dir = root.join("main/.git");
        fs::create_dir_all(&git_dir).unwrap();
        fs::create_dir_all(&common_dir).unwrap();
        fs::create_dir_all(common_dir.join("refs/heads")).unwrap();
        fs::write(
            root.join(".git"),
            format!("gitdir: {}\n", git_dir.display()),
        )
        .unwrap();
        fs::write(git_dir.join("commondir"), "../..\n").unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/hygiene\n").unwrap();
        fs::write(common_dir.join("HEAD"), "ref: refs/heads/master\n").unwrap();
        fs::write(common_dir.join("refs/heads/hygiene"), "").unwrap();
        fs::write(common_dir.join("refs/heads/master"), "").unwrap();
        let watched = watched_paths(&root);
        assert_eq!(
            watched,
            vec![
                normalize(git_dir.join("HEAD")),
                // Nothing of the worktree's own git directory beyond its
                // HEAD is there: its refs live beside the shared ones.
                normalize(common_dir.join("HEAD")),
                normalize(common_dir.join("refs/heads/hygiene")),
                normalize(common_dir.join("refs/heads/master")),
            ]
        );
        drop_fixture(&root);
    }

    #[test]
    fn a_worktree_without_a_commondir_file_shares_its_own_directory() {
        let root = fixture_root("no-commondir");
        let git_dir = root.join("main/.git/worktrees/wt");
        fs::create_dir_all(&git_dir).unwrap();
        fs::create_dir_all(git_dir.join("refs/heads")).unwrap();
        fs::write(
            root.join(".git"),
            format!("gitdir: {}\n", git_dir.display()),
        )
        .unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/wt\n").unwrap();
        fs::write(git_dir.join("refs/heads/wt"), "").unwrap();
        let watched = watched_paths(&root);
        assert_eq!(
            watched,
            vec![
                normalize(git_dir.join("HEAD")),
                normalize(git_dir.join("refs/heads/wt")),
            ]
        );
        drop_fixture(&root);
    }

    #[test]
    fn a_detached_head_watches_no_reference_file() {
        let root = fixture_root("detached");
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(
            root.join(".git/HEAD"),
            "0123456789abcdef0123456789abcdef01234567\n",
        )
        .unwrap();
        let watched = watched_paths(&root);
        // The hash a detached head holds is written into `HEAD` itself, so
        // a commit moves the file the watch list already names.
        assert_eq!(watched, vec![root.join(".git/HEAD")]);
        drop_fixture(&root);
    }

    #[test]
    fn a_checkout_without_a_head_file_watches_nothing() {
        let root = fixture_root("no-head");
        fs::create_dir_all(root.join(".git")).unwrap();
        let watched = watched_paths(&root);
        assert_eq!(watched, Vec::<PathBuf>::new());
        drop_fixture(&root);
    }

    #[test]
    fn no_dot_git_at_all_watches_nothing() {
        let root = fixture_root("no-git");
        assert!(watched_paths(&root).is_empty());
        drop_fixture(&root);
    }
}
