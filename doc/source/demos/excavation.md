# The abandoned mine

Follow the rails past the crystal chamber to AU 07. The pick changes
both the visible rock and the surface that stops the player.

![Rails through a chamber of blue and violet crystals](../images/demos/crystals.jpg)

## Run it

From the repository root with [Godot and Rust installed](index.md#run-from-source).

```sh
bash rust/demo/start.sh res://mine/mine.tscn
```

Use **WASD** and the mouse, **Shift** to run, **Space** to jump and
**L** for the headlamp. **T** starts or ends the guided tour. Follow
the broken track across the timber bridge or press **M** to reach the
vein. Press **R** to return to the portal and **Esc** to quit.

To start directly at the working face, run

```sh
bash rust/demo/start.sh res://mine/mine.tscn -- --ore
```

## Test the roof

![A branch of gold exposed at the working face](../images/demos/ore.jpg)

1. Click the grey rock beside the gold. Then aim along the bright seam.
   Hold **E** for repeated strikes. The counter records only removed ore.
2. Step back and hit one yellow-banded post twice. Look up. The other
   post still carries the roof.
3. Break the second post. Try to walk towards the seam through the
   fallen blocks. Return with **M** to see that the excavation persists.

![The roof covers the vein after the second post breaks](../images/demos/cave-in.jpg)

The two marked posts control this collapse. Removing arbitrary rock
from the vein does not trigger a structural solve for the whole cavern.
For repeated cuts on a structural mesh, try the [fortress](../shattered-coast.md).

## Repeat with the same starting rock

Relaunch the expedition and break the posts in the opposite order.
For a control with no collapse, mine the seam with both posts in place.
On touch screens, drag on the left to walk, drag on the right to look,
and tap the lower right to swing.

The [vein implementation](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/mine/vein.gd)
counts newly removed cells and rebuilds the mesh and collider from the same
triangles. See the [ore comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/ore-collapse/README.md)
for recorded outcomes.

---

[All demos](index.md) · [Breach the lake](flood.md) · [Collision shapes](../physics_collision.md)
