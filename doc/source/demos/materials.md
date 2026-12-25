# Wood and stone

Can moisture buy a wall another hit? At the great hall, the colour of the
cedar and the weight it can carry change together.

![Cedar panels and the fireplace inside the great hall](../images/shattered/hall.webp)

## Run it

From the repository root with [Godot and Rust installed](index.md#run-from-source).

```sh
bash rust/demo/start.sh
```

Press **7**. Face the entrance and choose two small, separate patches of
cedar beside the lantern. Keep the brush radius fixed.

1. Wet the right patch with **Y**.
2. Heat each patch with **T**. Let each edit finish before the next pulse.
3. Repeat. The dry spot chars on pulse two. The right spot needs a third
   pulse because the first one dried the wood.
4. Toggle **R**, then left-click each patch to restore it. Toggle **R**
   again before cutting.

![The dry patch chars first and the player restores both patches](../images/shattered/timber-repair.webp)

## Make the damage matter

Widen the brush and char a band below the lamp. Watch the boards under
the roof. The wall can lose enough strength to fail while the timber is
still connected. The brush acts locally, with no heat diffusion between
pulses. The [material catalogue](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/MATERIALS.md)
defines the material states and transitions.

![The weakened wall fails beneath the lamp](../images/shattered/timber-overload.webp)

## Compare six impact responses

This separate recorded test delivers 40 kJ of normal impact energy to
each panel. Compare the width of the damage with its depth. The material
profile sets a threshold and controls how energy changes the cut.
To repeat an impact on your own model, use the
[impact API](../fracture.md#use-energy-and-material-strength).

![Glass, timber, masonry and other panels after equal-energy impacts](../images/shattered/materials.webp)

## From a mesh to moving pieces

In this test a [two-material Blender panel](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/tests/fixtures/panel.glb)
stays intact on the left. The other copies receive identical strokes.
Follow the exposed edges as the smooth and cube surfaces update.
Jolt takes over when the last connection breaks.

![The source panel beside smooth and cube copies that break loose](../images/shattered/import-collapse.webp)

---

[All demos](index.md) · [Fortress controls](../shattered-coast.md#open-a-passage) · [Import a mesh](../fracture.md)
