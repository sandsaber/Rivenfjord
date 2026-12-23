"""Exercise late join, stale hits, and recovery while water is flowing."""
import argparse
import base64
from contextlib import ExitStack
import json
from pathlib import Path
import socket
import struct
import tempfile

from check_edits import owner
from check_live import crc, decode
from check_world import crash, send, serve, wait_log

HEADER = struct.Struct("<7I")


def expand_town(delta, base):
    assert len(base) > 7 and delta[6] == base[6]
    result = bytearray(base)
    result[:7] = delta[:7]
    result[4] &= 127
    blocks = (len(base)-7+27)//28
    pos = 7+(blocks+7)//8
    for i in range(blocks):
        if delta[7+i//8] & (1 << (i%8)):
            at = 7+28*i
            count = min(28,len(base)-at)
            result[at:at+count] = delta[pos:pos+count]
            pos += count
    assert pos == len(delta)
    return bytes(result)


class Client:
    def __init__(self, stack, port, name, multi=False, drift=False, impact=False, chain=False, district=False, wake=False, repeat=False, rooms=False):
        district |= rooms
        wake |= repeat
        district |= wake
        chain |= district
        impact |= chain
        self.impact = impact
        self.district = district
        self.deltas = 0
        drift |= impact
        codec = "packed12" if rooms else "packed11" if repeat else "packed10" if wake else "packed9" if district else "packed7" if chain else "packed6" if impact else "packed5" if drift else ("packed4" if multi else "packed3")
        self.size = 208 if drift else (36 if multi else HEADER.size)
        self.socket = stack.enter_context(socket.create_connection(("127.0.0.1", port), timeout=5))
        self.stream = stack.enter_context(self.socket.makefile("rb"))
        send(self.socket, type="join", name=name, codec=codec)
        self.welcome = json.loads(self.stream.readline())
        assert self.welcome["codec"] == codec
        self.last = None
        self.mask = b""

    def read(self):
        while True:
            line = self.stream.readline()
            msg = json.loads(line)
            if msg["type"] != "lobby":
                break
        assert msg["epoch"] == self.welcome["epoch"]
        water = base64.b64decode(msg["cellar"], validate=True)
        if msg["base"] == -1:
            self.owners = msg["owners"]
            raw = line[line.index(b'"owners":')+9:line.rindex(b"]")+1]
            self.prefix = struct.pack("<II", msg["revision"], crc(raw))
            self.mask = water[self.size:]
        else:
            assert len(water) == self.size
            water += self.mask
        tick, opened, tank, room, flow, height, shape = HEADER.unpack_from(water)
        assert tick == msg["tick"] and room + tank == 81_600_000 and flow <= room
        assert opened <= tick and height >= (450_000 if self.size == 208 else 560_000) and shape == crc(self.mask)
        times = struct.unpack_from("<2I", water, 28) if self.size >= 36 else ()
        assert all(t <= tick for t in times)
        assert len(self.mask) == (476 if opened or any(times) else 0)
        assert bool(opened) == (owner(self.owners, 127) != owner(self.owners, 128))
        self.town = base64.b64decode(msg["town"], validate=True) if self.impact else b""
        if self.district and self.town[4] & 128:
            assert msg["base"] != -1 and self.last[0] == msg["base"]
            self.town = expand_town(self.town,self.previous)
            self.deltas += 1
        self.previous = self.town
        state = decode(line, msg, self.last, len(self.owners), self.prefix+water+self.town)
        self.last = tick, state
        send(self.socket, type="ack", tick=tick, hash=msg["hash"])
        return tick, msg["hash"], water

    def split(self, seq, member, epoch=None):
        send(self.socket, type="split", seq=seq, epoch=epoch or self.welcome["epoch"],
             member=member, **owner(self.owners,member)["key"])


def check(scene, root, multi=False, drift=False):
    mode = "serve-breaches" if multi else "serve-flood"
    if drift:
        mode = "serve-drift"
    world = root/"world"
    samples = {}
    log = root/"first.log"
    with serve(log, mode, scene/"ready.json", scene/"restart.visual.json", world) as (proc, port, epoch):
        with ExitStack() as stack:
            old = stack.enter_context(socket.create_connection(("127.0.0.1",port),timeout=5))
            send(old,type="join",name="Old",codec="packed4" if drift else ("packed3" if multi else "packed2"))
            assert old.recv(1) == b""
            a, b = [Client(stack,port,name,multi,drift) for name in ("One","Two")]
            send(b.socket, type="collapse", seq=1)
            for tick in range(0,181,3):
                t, digest, water = a.read()
                assert b.read() == (t,digest,water) and t == tick
                samples[tick] = water
                if tick == 6:
                    send(a.socket, type="split", seq=1, epoch=epoch, id=127, generation=1, member=128, ml=1)
                    a.split(2, 128, epoch+1)
                    a.split(3, 92)
                if multi and tick == 12:
                    for seq, target, key in [(2,0,epoch+1),(2,0,epoch),(3,0,epoch),(4,2,epoch)]:
                        send(b.socket,type="pierce",seq=seq,target=target,epoch=key)
                if multi and tick == 30:
                    assert HEADER.unpack_from(water)[3] > 0
                    assert struct.unpack_from("<2I",water,28)[1] == 0
                    send(b.socket,type="pierce",seq=5,target=1,epoch=epoch)
                if tick == 45:
                    if multi:
                        upper, middle = struct.unpack_from("<2I",water,28)
                        assert 12 < upper < middle <= 45 and HEADER.unpack_from(water)[3] > HEADER.unpack_from(samples[30])[3]
                    assert HEADER.unpack_from(water)[1] == 0
                    a.split(4,128)
                    a.split(4,128)
                if tick == 90:
                    assert HEADER.unpack_from(water)[3] > 0
                    late = Client(stack,port,"Late",multi,drift)
                    joined, _, joined_water = late.read()
                    assert joined == late.welcome["tick"] and joined >= 90
                    assert HEADER.unpack_from(joined_water)[1] == HEADER.unpack_from(water)[1]
                    if multi:
                        assert joined_water[28:36] == water[28:36]
                        assert joined_water[a.size:] == water[a.size:] != samples[45][a.size:]
                        if drift:
                            assert struct.unpack_from("<I",water,36)[0] > 0
                    late.stream.close()
                    late.socket.close()
            wait_log(proc,log,"COMMIT tick=150 ")
            crash(proc)
    assert log.read_text().count("SPLIT peer=") == 2 and log.read_text().count("REJECT peer=") >= 4
    if multi:
        assert log.read_text().count("PIERCE peer=") == 2 and log.read_text().count("REJECT peer=") >= 7
    with serve(root/"recover.log", "recover-world", world) as (proc,port,new_epoch):
        assert epoch != new_epoch
        with ExitStack() as stack:
            a,b = [Client(stack,port,name,multi,drift) for name in ("One","Two")]
            assert a.welcome["restored_at"] == b.welcome["restored_at"] == 150
            for tick in range(150,181,3):
                t,digest,water = a.read()
                assert b.read() == (t,digest,water) and t == tick and water == samples[tick]
    print(mode,"PASS  late join",joined,"  recovery 150..180  ml",HEADER.unpack_from(water)[3])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture",type=Path)
    args = parser.parse_args()
    for multi,drift in ((False,False),(True,False),(True,True)):
        with tempfile.TemporaryDirectory() as root:
            check(args.fixture.resolve(),Path(root),multi,drift)
