"""Check that the D2 comparison catches stale halos, probes and restores."""
from hashlib import sha256
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from stream_report import check_state, validate_trace


class StreamReport(unittest.TestCase):
    def test_return_requires_the_same_world_geometry_and_sweeps(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            data = {"probe": bytes([1]*4), "mesh": b"faces", "world": b"state"}
            ref = [45, [True]*4, sha256(data["mesh"]).hexdigest(), sha256(data["world"]).hexdigest()]
            for name, value in data.items():
                (path/f"225.{name}").write_bytes(value)
            check_state(path, 225, ref)
            for name, value in data.items():
                (path/f"225.{name}").write_bytes(value[:-1])
                with self.assertRaises(ValueError):
                    check_state(path, 225, ref)
                (path/f"225.{name}").write_bytes(value)

    def test_resident_updates_only_edited_chunks_and_neighbors(self):
        events = {20: (29, 20), 40: (30, 20), 64: (42, 20), 79: (43, 0),
                  106: (44, 48), 125: (45, 48), 255: (46, 20)}
        tick, builds = 27, 16
        rows = []
        for i in range(270):
            tick, dirty = events.get(i, (tick, 0))
            builds += 2 if dirty else 0
            rows.append([i, tick, 65535, dirty, builds, 0, 100, 1])
        validate_trace(rows, False, False)
        for i, index, bad in [(20, 3, 4), (79, 3, 20), (240, 1, 44), (255, 4, 26)]:
            broken = [r[:] for r in rows]
            broken[i][index] = bad
            with self.assertRaises(ValueError):
                validate_trace(broken, False, False)
        with self.assertRaises(ValueError):
            validate_trace(rows, True, False)
