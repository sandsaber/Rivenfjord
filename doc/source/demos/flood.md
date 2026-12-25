# Lake breach

The wall at LAKE 03 holds back a reservoir. Make a narrow opening,
then watch what happens when the same flow encounters loose timber.

![Water pouring onto the rails through a hole in the lake wall](../images/demos/breach.jpg)

## Run it

From the repository root with [Godot and Rust installed](index.md#run-from-source).

```sh
bash rust/demo/start.sh res://mine/mine.tscn -- --flood
```

Click twice near the centre of the wall, keeping the crosshair on
the same spot. The first strike leaves a layer of rock. The second
opens the channel. Widen it and watch discharge and depth on the display.
**F** returns you to the seal while the water keeps moving.

## Change the downstream route

| Run | Before opening the seal | Watch for |
| --- | --- | --- |
| Clear channel | Leave the posts intact. | Water follows the track. |
| Rubble | Turn around and break both striped posts at DRAIN 03. | Fallen rock redirects the stream. |
| Timber jam | Leave the roof up. Open the centre and make a through-cut on each side. | Sleepers collect against the hanging bars. A large enough level difference releases the rack. |

Relaunch between runs. For a stronger rack, repeat the third run with

```sh
bash rust/demo/start.sh res://mine/mine.tscn -- --flood --braced
```

## Follow the falling water

Press **G** to open SPILLWAY 04. Press it again to close the outlet.
Try this before breaching the wall, then open both paths. They draw
from the same reservoir.

![A sheet of water falls from the timber spillway](../images/demos/spillway.jpg)

The grid moves water along the floor. Airborne parcels carry part of
the flow over a drop and return their volume when they land. Run the
three-outlet version and press **G** to open all gates together.

```sh
bash rust/demo/start.sh res://mine/mine.tscn -- --flood --three-falls
```

Append `--grid-water` for the grid alone or `--fixed-water` to hold
parcel detail fixed. The [water guide](../mine.md#what-each-scene-runs)
explains the transfer and grid options.

---

[All demos](index.md) · [Stacked galleries](underflow.md) · [Timber jam study](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-jam/README.md)
