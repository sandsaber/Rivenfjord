//! What the build script of the extension needs to know about the git
//! checkout it builds from. `build.rs` pulls this file in with `#[path]`
//! and compiles it into the build script; `lib.rs` pulls it in again under
//! `#[cfg(test)]`, so the reading of git's answers and the derivation of the
//! watched paths are unit-tested by `cargo test`.

use std::path::{Path, PathBuf};

/// What `VoxelEngine.get_version_git_hash` reports when the library was
/// built from sources no git names a commit of: a source archive, or a
/// checkout whose git is broken. Never an empty string.
pub const NOT_A_GIT_CHECKOUT: &str = "not-a-git-checkout";

/// The two directories git names for a checkout in its answer to
/// `rev-parse --path-format=absolute --git-dir --git-common-dir`: the git
/// directory on the first line and the one its refs are shared with on the
/// second, both absolute. `None` when the answer is not that.
pub fn directories(answer: &str) -> Option<(PathBuf, PathBuf)> {
    let mut lines = answer.lines().map(str::trim);
    let git_dir = PathBuf::from(lines.next()?);
    let common_dir = PathBuf::from(lines.next()?);
    (git_dir.is_absolute() && common_dir.is_absolute()).then_some((git_dir, common_dir))
}

/// The files and directories whose changes mean the commit the checkout
/// holds has moved: the `HEAD` of each directory (a worktree's git directory
/// has its own; its refs are in the common one), the `packed-refs` of each,
/// a `reftable` directory, and `refs/heads` of each. A directory is watched
/// whole, so a branch ref written loose is seen whether or not the refs
/// were packed before. A path that does not exist is left out: cargo runs
/// the script again when a path it watches goes missing, and a script that
/// named a missing path again would run at every build.
pub fn watched_paths(git_dir: &Path, common_dir: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for dir in [git_dir, common_dir] {
        candidates.push(dir.join("HEAD"));
        candidates.push(dir.join("packed-refs"));
        candidates.push(dir.join("reftable"));
        candidates.push(dir.join("refs/heads"));
    }
    let mut watched = Vec::with_capacity(candidates.len());
    for path in candidates {
        if path.exists() && !watched.contains(&path) {
            watched.push(path);
        }
    }
    watched
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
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
    fn git_names_two_absolute_directories() {
        assert_eq!(
            directories("/repo/.git/worktrees/wt\n/repo/.git\n"),
            Some((
                PathBuf::from("/repo/.git/worktrees/wt"),
                PathBuf::from("/repo/.git")
            ))
        );
        assert_eq!(
            directories("/repo/.git\n/repo/.git"),
            Some((PathBuf::from("/repo/.git"), PathBuf::from("/repo/.git")))
        );
    }

    #[test]
    fn an_answer_that_is_not_two_absolute_directories_is_none() {
        // One line; a relative line, as a git older than 2.31 gives for the
        // common directory; nothing; a failure on the way.
        assert_eq!(directories("/repo/.git\n"), None);
        assert_eq!(directories("/repo/.git\n../..\n"), None);
        assert_eq!(directories(""), None);
        assert_eq!(directories("fatal: not a git repository\n"), None);
    }

    #[test]
    fn a_plain_checkout_watches_its_head_its_refs_and_what_else_is_there() {
        let root = fixture_root("plain");
        let git_dir = root.join(".git");
        fs::create_dir_all(git_dir.join("refs/heads")).unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(git_dir.join("packed-refs"), "").unwrap();
        // `refs/heads` is watched whole, empty as it is here: the first
        // commit of a checkout is a ref written into it.
        assert_eq!(
            watched_paths(&git_dir, &git_dir),
            vec![
                git_dir.join("HEAD"),
                git_dir.join("packed-refs"),
                git_dir.join("refs/heads"),
            ]
        );
        drop_fixture(&root);
    }

    #[test]
    fn a_worktree_watches_its_own_head_and_the_shared_refs() {
        let root = fixture_root("worktree");
        let git_dir = root.join("main/.git/worktrees/wt");
        let common_dir = root.join("main/.git");
        fs::create_dir_all(&git_dir).unwrap();
        fs::create_dir_all(common_dir.join("refs/heads")).unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/hygiene\n").unwrap();
        fs::write(common_dir.join("HEAD"), "ref: refs/heads/master\n").unwrap();
        fs::write(common_dir.join("refs/heads/hygiene"), "").unwrap();
        assert_eq!(
            watched_paths(&git_dir, &common_dir),
            vec![
                git_dir.join("HEAD"),
                // The worktree's git directory has nothing else; its refs
                // live beside the shared ones.
                common_dir.join("HEAD"),
                common_dir.join("refs/heads"),
            ]
        );
        drop_fixture(&root);
    }

    #[test]
    fn a_checkout_with_nothing_but_a_head_watches_that_head() {
        // A detached head keeps its hash in `HEAD` itself.
        let root = fixture_root("detached");
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(
            root.join(".git/HEAD"),
            "0123456789abcdef0123456789abcdef01234567\n",
        )
        .unwrap();
        assert_eq!(
            watched_paths(&root.join(".git"), &root.join(".git")),
            vec![root.join(".git/HEAD")]
        );
        drop_fixture(&root);
    }

    #[test]
    fn a_reftable_checkout_watches_its_tables() {
        let root = fixture_root("reftable");
        fs::create_dir_all(root.join(".git/reftable")).unwrap();
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(
            watched_paths(&root.join(".git"), &root.join(".git")),
            vec![root.join(".git/HEAD"), root.join(".git/reftable")]
        );
        drop_fixture(&root);
    }
}
