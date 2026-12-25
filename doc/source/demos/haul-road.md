# Haul Road

Follow a loaded cart beneath a lift gate. The observer keeps moving
even if the cart hits a fallen span. Use the cart’s position on the
rails to judge whether the route stayed open.

![A miner follows a loaded cart beneath a gate](../images/demos/haul.jpg)

## Run it

From the repository root with [Godot and Rust installed](index.md#run-from-source).

```sh
bash rust/demo/start.sh res://mine/haul.tscn
```

The run starts automatically and lasts ten seconds. Press **R** to
restart or **Esc** to leave. **Space** toggles the collapse before
the first support cut. The scene uses a fresh map on every run and
leaves the Deep Shift save alone.

## Compare the same route

On the first run, leave the controls alone. Watch the gate rise and
the cart advance. The simulation cuts a post at tick 350 and another
at tick 388. The second span falls across the track.

![The cart faces a pile of stone beneath the second span](../images/demos/blocked.jpg)

Run the intact control and watch the same stretch beyond the gate.

```sh
bash rust/demo/start.sh res://mine/haul.tscn -- --intact
```

In the [three-device test](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-haul/README.md)
the blocked cart stopped 3.90 m short. The miner kept footing through
three terrain page changes. This scene plays a fixed route. To swing
the pick yourself, open [Deep Shift](deep-shift.md).

---

[All demos](index.md) · [Walk the mine](excavation.md) · [Physics and collision](../physics_collision.md)
