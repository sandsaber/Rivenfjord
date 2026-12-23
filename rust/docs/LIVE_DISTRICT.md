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
