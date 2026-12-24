import hashlib
from pathlib import Path
import struct
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from recovery_lab import Replica


def view(tick, points=((2, 4, 6),)):
    data = struct.pack("<8i", tick, 63, int(tick >= 420), len(points), 0, 1000, 2, 230)
    data += struct.pack("<19f", *([0.]*18), 72.)*12 + bytes(256+2048)
    return data+b"".join(struct.pack("<4i", *xyz, 1) for xyz in points)


def patch_bytes(data, base=0, offsets=None):
    if offsets is None:
        offsets = range(0, len(data), 512)
    return (data[:4]+struct.pack("<ii", base, len(data))+hashlib.sha256(data).digest()
            + b"".join(struct.pack("<I", i)+data[i:i+512] for i in offsets))


class RecoveryLab(unittest.TestCase):
    def setUp(self):
        self.client = Replica()
        self.start = patch_bytes(view(241))
        self.assertEqual(self.client.apply(self.start), view(241))

    def test_duplicates_gaps_and_corruption_cannot_advance_base(self):
        valid = patch_bytes(view(242), 241, [0])
        for bad in [self.start, patch_bytes(view(243), 241), valid[:-1], valid[:44],
                    patch_bytes(view(242), 241, [0, 0]), patch_bytes(view(242), 241, [5])]:
            with self.assertRaises(ValueError):
                self.client.apply(bad)
            self.assertEqual((self.client.tick, self.client.view), (241, view(241)))
        self.assertEqual(self.client.apply(valid), view(242))

    def test_reject_duplicate_grains_even_with_matching_digest(self):
        with self.assertRaises(ValueError):
            self.client.apply(patch_bytes(view(242, ((1, 2, 3),)*2), 241))
        self.assertEqual(self.client.view, view(241))

    def test_removal_truncates_previous_view(self):
        edited = view(242, ())
        self.assertEqual(self.client.apply(patch_bytes(edited, 241, [0])), edited)

    def test_joint_mask_cannot_replace_changes_to_sediment(self):
        shifted = view(242, ((2, 3, 6),))
        with self.assertRaises(ValueError):
            self.client.apply(patch_bytes(shifted, 241, [0]))
        self.assertEqual(self.client.apply(patch_bytes(shifted, 241, [0, 3072])), shifted)
