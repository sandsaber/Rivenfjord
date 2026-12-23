"""Sample a Jolt room with an open ground-floor passage and two failing side walls."""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import struct
import tempfile

from check_flood import Client
from check_rooms import wall
from check_world import send, serve
from rockfall_report import require


def poses(town):
    offset = 7
    for _ in range(town[6]):
        lot, count, _, source, mode, flags = struct.unpack_from("<BBIBBB",town,offset)
        offset += 9
        if lot == 117:
            require(count==5 and source==254 and mode==1,"wrong room")
            return flags & 15, [struct.unpack_from("<7f",town,offset+i*28) for i in (1,3,4)]
        offset += count*28
    raise ValueError("missing room")


def capture(scene):
    rows = []
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        with serve(root/"server.log","serve-rooms",scene/"ready.json",scene/"restart.visual.json",
                   root/"world") as (_,port,_), ExitStack() as stack:
            a,b = [Client(stack,port,name,rooms=True) for name in ("One","Two")]
            send(b.socket,type="collapse",seq=1)
            for tick in range(0,781,3):
                frame = a.read()
                require(frame==b.read() and frame[0]==tick and a.town==b.town,"replicas differ")
                if tick==357:
                    for seq,(panel,at) in enumerate([(2,450),(0,456),(1,582),(3,582)],1):
                        wall(a,seq,panel,at=at)
                if tick>=579:
                    mask, parts = poses(a.town)
                    require(mask==(10 if tick<582 else 0),"unexpected support state")
                    rows.append(parts)
    require(rows[0][2][1]-rows[-1][2][1]>1.8,"upper storey failed to drop")
    return rows


if __name__=="__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture",type=Path)
    parser.add_argument("output",type=Path)
    args = parser.parse_args()
    frames = capture(args.fixture.resolve())
    args.output.write_text(json.dumps(frames,separators=(",",":"))+"\n")
    print(len(frames),"frames",frames[0],frames[-1])
