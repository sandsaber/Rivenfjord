# Harbour district experiments

## 10.6 · A wall hits the next house

Run `python3 scripts/physics/check_chain.py <fixture>` from `rust/` with the
[10.5 setup](LIVE_IMPACT.md). Use `serve-chain` and `--town=chain` for the
paired run. The server schedules gallery and wall cuts at ticks 102 and 438.
In `play-chain` players choose when to cut. Format 7 and packed7 preserve
the source lot and panel. The impact mode still uses format 6.

With the same gallery cut in a local sweep, direct hits broke lots 110, 109
and 113 at ticks 346, 395 and 401. Only the chain run broke lot 108.
Wall 7 from lot 109 weighed 1,858 kg and struck at 4.59 m/s with an
estimated impulse of 2,306 N·s at tick 450. The filter requires a wall
of at least 1,200 kg, closing speed above 3.5 m/s, impulse above 2,000 N·s
and origins within 10 m. These are scene tuning values. Direct strikes
win ties with secondary damage. Each directly hit lot can break at most
one neighbour. Tests cover a light wall, a roof, a separating contact,
a distant target and an attempted second hop.

The paired Mac and A16 recording reached six active lots and four broken
houses. Both clients acknowledged all 261 states through tick 780 (final
CRC32C `b74223a7`). The gap between captured views was six ticks at the
median, nine at p95 and twelve at worst, including USB transfer. Capture
is independent of the frame benchmark. The loopback check joined at 420,
killed the server after commit 450 and compared the first restored town
packet byte for byte before following both clients to 780.

For a local comparison use
`python3 scripts/physics/district_movie.py <capture> <output.mp4> 10.6`.
The two views share a host clock. Playback slows around contact.

## 10.7 · Two independent sections

Use `serve-district`, `--town=district` and
`python3 scripts/physics/check_district.py <fixture>`. The secondary
impact splits the target along its ridge. Each section has three walls
per storey and a roof slope. Combined mass is unchanged. The local X
coordinate of the hit selects which pier fails. Static Jolt boxes keep
the other section in place. The benchmark pries its bottom course
outwards at 3 m/s after 105 ticks. The remaining panels fall under
gravity. This is a scripted second cut in a two-pier model.

The server committed the partial state at tick 450 and the last cut at
555. Both restarts returned the exact town packet. The supported section
kept its original transforms until the cut and moved by 600. Late clients
joined during and after motion. The paired recording matched 261 states
(final `ae294894`) and used 751,231 frame bytes per client. The original
packed8 run retired the last house at 765.

The separate `destruction_stress` suite checks the beam, arch, lateral
strike and repair response. In the core test
`loaded_waist_recovers_after_repair_in_either_mesh_mode` the same 3,000 kg
load takes the narrowed pillar above capacity (1.0464). Restoring the
missing material removes that overload. Live town repairs remain open.

## 10.8 · Sleep and traffic

The 210-tick cutoff froze a panel moving at 8.39 m/s on lot 113.
In district mode Jolt now puts individual pieces to sleep. A sleeping
panel becomes a static collider until its lot retires. It cannot wake on
another strike. After the last panel sleeps the server removes those
colliders and keeps the final transforms. Long motion can occupy one of
the eight live slots indefinitely. The 24-lot limit and the 210-tick
window for secondary damage remain. A test hits 24 lots in a single step
and checks that eight still move past the former deadline.

| Mac and A16 capture | Frame bytes per peer | Final CRC32C |
|---|---:|---|
| 10.7 timed cutoff | 751,231 | ae294894 |
| Same cutoff with delta encoding | 659,715 | ae294894 |
| Sleep and delta encoding | 733,947 | 75f4e0a7 |

With identical motion the delta saved 12.2%. With continued motion the
net saving was 2.3%. The final capture had 18 of 48 panels asleep and
four lots still active at tick 780. All 261 receipts matched per pair.
Neither the footage nor this short run establishes long-term equilibrium.

Packed9 retains the full header and marks a delta in the high bit of the
hot count. A bitmap selects changed 28-byte blocks of the remaining stream.
The checksum covers the original bytes. Joins, keyframes, changes of size
and dropped bases supply the complete stream. Format 9 persists resting
panels. Loading format 8 keeps previously frozen poses. The district check
also truncates its final temporary checkpoint and verifies fallback to 750.

## 10.9 · Mobile stability

The Mac used the high profile at 1280 × 720 with a 60 FPS cap. The
Galaxy A16 used the low profile at 1560 × 720 with a 0.75 rendering scale.
Both clients followed the same approach, impact and pullback. Each run
started a fresh server and clients. The A16 reference used detailed houses
out to 43 m. The tuned profile switches at 33 m, shares fragment meshes
and keeps roof shadows while dropping individual wall shadow casters.
Only the low district profile changes by default.

| Run | Device | FPS | p95 ms | p99 ms | Worst ms | >25 ms | >50 ms | Frames |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 reference | A16 | 50.6 | 27.64 | 32.12 | 36.82 | 36 | 0 | 664 |
| 2 tuned | A16 | 51.2 | 26.52 | 30.43 | 33.77 | 36 | 0 | 670 |
| 3 tuned | A16 | 51.0 | 23.09 | 30.20 | 43.04 | 29 | 0 | 669 |
| 4 reference | A16 | 50.2 | 28.77 | 32.68 | 56.20 | 45 | 1 | 657 |
| 1 | Mac | 60.0 | 19.04 | 20.51 | 22.56 | 0 | 0 | 787 |
| 2 | Mac | 60.0 | 19.12 | 20.31 | 24.03 | 0 | 0 | 787 |
| 3 | Mac | 60.0 | 19.19 | 20.50 | 23.99 | 0 | 0 | 787 |
| 4 | Mac | 60.0 | 19.17 | 20.51 | 23.67 | 0 | 0 | 786 |

| Run | A16 approach p95 ms | Impact p95 ms | Pullback p95 ms | Impact draws / shadow draws (median) | Server step p95 / p99 ms |
|---|---:|---:|---:|---:|---:|
| 1 | 28.24 | 23.74 | 29.03 | 360 / 276 | 1.280 / 1.537 |
| 2 | 28.97 | 28.00 | 22.60 | 359 / 235 | 1.296 / 1.551 |
| 3 | 23.12 | 27.56 | 22.89 | 358 / 235 | 1.318 / 1.760 |
| 4 | 31.02 | 27.95 | 22.77 | 360 / 276 | 1.282 / 1.621 |

The tuned runs had fewer frames above 25 ms overall (65/1,339 versus
81/1,321). Impact p95 did not consistently improve. Two runs per setting
cannot establish thermal stability. Server steps include town work and
exclude saves and network writes. Peak occupancy was six hot lots and
four live houses. Each client received 733,947 frame bytes in each run.

The separate recording matched all 261 updates (final CRC32C
`342b9e62`). The gap between captured views was six ticks at the median
and nine at p95 including transfer. A single sample near tick 600 gave
752,286 KiB PSS on Android, 658,480 KiB RSS for the Mac client and
156,944 KiB RSS for the server. These use different accounting methods.
Across all five runs the town checksums matched at every broadcast.
The independently timed water commands can change the overall world hash.

Build two Android clients with `android_client.py --town district --auto-cut`,
adding `--reference-district` to the control. Use `measure_frames.py` with
`--variant drift --town district` for each installed build in the order
above. Add `--record` to both tools for the fifth run. From `rust/` run
`python3 scripts/physics/district_report.py run1 run2 run3 run4 capture`
to verify the sequence, checksums, rendered lots, budgets and timing data.
