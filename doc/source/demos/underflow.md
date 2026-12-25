# Underflow

Three galleries occupy the same horizontal coordinates. The upper one
starts full of water, the middle one dry and the lower one partly
flooded. Give the water a path that requires it to travel sideways.

![Water flowing between three stacked mine levels](../images/demos/cascade.jpg)

## Run it

From the repository root with [Godot and Rust installed](index.md#run-from-source).

```sh
bash rust/demo/start.sh res://mine/levels.tscn
```

## Cut a staggered cascade

1. In the cutaway, click or tap the top floor once. Half a metre of rock
   comes away. The middle gallery should still be dry.
2. Strike the **same spot** again. The water now falls through the shaft.
3. Open the middle floor farther along. Watch the front of the stream
   reach that second opening before it drops to the bottom pool.

Press **1**, **2** or **3** to enter a gallery. Use **WASD**, the mouse and
left click to explore and strike. Press **Tab** to return to the cutaway.
The bottom slab stays intact.

## Save during a fall

Press **F5** while water is between floors. **Esc** also saves before
leaving. The scene writes `user://underflow` every five simulation
seconds. Water travelling through a shaft counts towards the saved total.

The [recovery test](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-levels/README.md)
restarted the process before the first water landed and checked all
100,800 litres, including water in flight. To compare the dense solver,
append `-- --reference-updates` to the launch command. Use equivalent
starting saves.

---

[All demos](index.md) · [Drill a cave seam](rift.md) · [Server restart during contact](../multiplayer.md#mine-contact-recovery)
