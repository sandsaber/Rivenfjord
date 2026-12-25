//! Run with cargo run --locked -p voxel-core --example support_paths.
use voxel_core::destruction::support::{CutError, SupportLayout};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A landing rests on two independent columns. A rail rests on the landing.
    let parts = ["west column", "east column", "landing", "rail"];
    let layout = SupportLayout::new(parts.len(), &[(0, 2), (1, 2), (2, 3)])?;
    let feet = [0, 1];
    let partial = layout.analyze(&feet, &[0])?;
    assert_eq!(partial.supported, [false, true, true, true]);
    assert!(partial.collapse.is_empty());

    let lost = layout.analyze(&feet, &[0, 1])?;
    assert_eq!(lost.collapse, [vec![2], vec![3]]);
    for (i, wave) in lost.collapse.iter().enumerate() {
        let names = wave.iter().map(|&id| parts[id]).collect::<Vec<_>>();
        println!("Wave {} releases {}", i + 1, names.join(", "));
    }

    // A delayed request survives the save, but its old revision does not match.
    let mut room = layout.state(0b0011, 0)?;
    let initial = room.revision();
    let first = room.cut(initial, 0b0001)?;
    assert_eq!(first.released, 0);
    let mut restored = layout.state(0b0011, first.removed)?;
    assert_eq!(restored.cut(initial, 0b0010), Err(CutError::StaleRevision));
    let last = restored.cut(first.revision, 0b0010)?;
    assert_eq!(last.released_ids().collect::<Vec<_>>(), [2, 3]);
    let retry = restored.cut(last.revision, 0b0010)?;
    assert_eq!((retry.removed, retry.released), (0, 0));

    // Reuse the same layout for another instance, with no inherited damage.
    assert_eq!(layout.supported_mask(0b0011, 0)?, 0b1111);

    // In a voxel post, adjacent cells can support each other in either direction.
    let post = SupportLayout::grid([2, 2, 8])?;
    let base = 0xf;
    let top = base << 28;
    let cut = base << 12;
    assert_eq!(post.supported_mask(base, cut)? & top, 0);
    assert_ne!(post.supported_mask(base, cut & !(1 << 12))? & top, 0);
    Ok(())
}
