"""Loopback A/B link for two castle peers. Shape game messages only."""
import argparse
import asyncio
import json
from pathlib import Path
import time

# Body messages are kept intact. Use a serial line in each direction and
# deterministic propagation jitter per tick, independent of join order.
RATE = 125_000  # 1 Mbit/s of application data
DELAY_MS = 35
JITTER_MS = 12


def stamp():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC)


# Drop one complete application delta, block delivery for 800 ms, then
# disconnect TCP. Stagger clients to keep one live view during each break.
FAULTS = {"Mac": (93, 231, 312), "A16": (135, 255, 393)}


async def bridge(reader, writer, profile, route, trace, name=None):
    queue = asyncio.Queue(128)

    async def enqueue():
        free = 0
        last = 0
        while raw := await reader.readline():
            now = stamp()
            packet = json.loads(raw)
            tick = packet.get("tick", 0)
            if name and packet["type"] == "welcome":
                packet["test_link"] = profile
                raw = json.dumps(packet, separators=(",", ":")).encode()+b"\n"
            if packet["type"] in ("packed", "frame"):
                trace.write(str(now).encode() + b" " + raw)
            due = now
            if profile == "storm" and route == 0:
                loss, stall, disconnect = FAULTS[name]
                step = tick % 780
                if step == loss:
                    print("DROP", name, tick, flush=True)
                    continue
                if step == stall:
                    print("STALL", name, tick, flush=True)
                    last = now + 800_000_000
                if step == disconnect:
                    print("BREAK", name, tick, flush=True)
                    break
            if profile in ("mobile", "storm"):
                # Phase the two directions differently. Preserve TCP ordering.
                delay, jitter = (85, 65) if profile == "storm" else (DELAY_MS, JITTER_MS)
                phase = (tick * 37 + route * 11) % (2 * jitter + 1)
                free = max(now, free) + len(raw) * 10**9 // RATE
                due = max(last, free + (delay + phase - jitter)*10**6)
                last = due
            await queue.put((due, raw))
        await queue.put(None)

    async def deliver():
        while item := await queue.get():
            due, raw = item
            if due > stamp():
                await asyncio.sleep((due - stamp()) / 1e9)
            writer.write(raw)
            await writer.drain()

    tasks = [asyncio.create_task(coro) for coro in (enqueue(), deliver())]
    try:
        await asyncio.gather(*tasks)
    finally:
        for task in tasks:
            task.cancel()


async def main(folder, profile):
    jobs = []
    connected = asyncio.Event()

    async def run(index, downstream, client):
        upstream, server = await asyncio.open_connection("127.0.0.1", 42824)
        with (folder/f"peer-{index}.wire").open("xb") as trace:
            try:
                await asyncio.gather(bridge(downstream, server, profile, 1, trace),
                                     bridge(upstream, client, profile, 0, trace))
            finally:
                server.close()
                client.close()

    def connect(reader, writer):
        if len(jobs) >= 2:
            writer.close()
            return
        jobs.append(asyncio.create_task(run(len(jobs), reader, writer)))
        if len(jobs) == 2:
            connected.set()

    async with await asyncio.start_server(connect, "127.0.0.1", 42821) as listener:
        print(f"Link {profile} ready", flush=True)
        await asyncio.wait_for(connected.wait(), 230)
        await asyncio.wait_for(asyncio.gather(*jobs), 60)
        listener.close()
    print("Link complete")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--profile", choices=["clean", "mobile"], default="mobile")
    args = parser.parse_args()
    asyncio.run(main(args.folder, args.profile))
