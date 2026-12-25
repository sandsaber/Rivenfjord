# Rift

The shaft straddles two streamed terrain pages. Follow the blue water
after opening and closing the seam. The green pool gives you a control
that should remain isolated.

![A shaft connects two blue pools above a separate green pool](../images/demos/rift.jpg)

## Run it

From the repository root with [Godot and Rust installed](index.md#run-from-source).

```sh
bash rust/demo/start.sh res://mine/cave.tscn
```

## Drill, plug and return

1. Press **Space** in the starting view to drill the seam.
2. Press **B** during the fall. The water already below the plug
   continues to drain. Press **Space** to reopen the shaft.
3. Hold the **right arrow** until the shaft leaves the window. Pan back
   with the **left arrow**. Compare the water levels with the green pool.
4. Left-click or tap to cut one column through the visible depth.
   Right-click to fill it. A plug needs room above it to displace water.

**F5** writes `user://cave-water.bin`. **Esc** saves before exit.
To keep all six terrain pages loaded, start with

```sh
bash rust/demo/start.sh res://mine/cave.tscn -- --resident
```

## Which state survives?

The local scene can unload terrain and collision while retaining the
water regions. The separate [B2 server test](../multiplayer.md#rift-recovery-during-eviction)
also evicts the hydraulic region and rebuilds it after a process restart.
Launching this page’s scene starts only the local simulation.

For your own cavity, the [custom grid example](../mine.md#custom-cavities)
specifies the cell order, rock encoding and water capacity.

---

[All demos](index.md) · [Three stacked levels](underflow.md) · [Research results](https://github.com/sandsaber/Rivenfjord/blob/master/research/cave-water/README.md)
