# Deep Shift

Can a flood continue when its source is out of sight? In Deep Shift,
the player moves through a small window of terrain. The water and roof
motion keep their own clock.

![A flooded rail cutting between two gold walls](../images/demos/shift.jpg)

## Run it

From the repository root with [Godot and Rust installed](index.md#run-from-source).

```sh
bash rust/demo/start.sh res://mine/shift.tscn
```

Use **WASD** and the mouse. Left-click or press **E** to strike. On touch
screens, drag on the left to walk, drag on the right to look and tap
the lower right to strike.

## Leave a change behind

1. Aim low on the gold wall and cut through both layers. Look for water
   advancing down the rails.
2. Follow the track to a stone span. Cut one timber support and watch
   the roof. Cut the other and wait for the stone to settle.
3. Open the gold side wall to give the water a way around the obstruction.
4. Continue past the next span, then walk back. The channel should
   still be open even after the visible chunks have been replaced.

**F5** saves now. **Esc** saves and exits. On the next launch you start
on the entrance track with the changed world. Both alternating
`user://deep-shift-play` slots belong to the same save.

## Isolate streaming work

Append `-- --reference-updates` to skip background preparation and
early activation. Compare the same crossing from equivalent saves.
The reference switch leaves the water model and graphics profile alone.

The [mine guide](../mine.md#what-each-scene-runs) explains how the
engine rejects stale pages and limits support checks. The
[C6 timings](../performance.md#tower-cuts-and-mine-ticks) measure
the simulation separately from installing the mesh and collider.

---

[All demos](index.md) · [Ride the haul road](haul-road.md) · [Terrain paging](../concepts/architecture.md#terrain)
