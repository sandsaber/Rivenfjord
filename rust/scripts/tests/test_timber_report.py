from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from timber_lab import validate


def replay():
    rows = []
    for case, limits in [("dry", (7223.9, 12137.933333)), ("wet", (5153.055, 9357.186667)),
                         ("cross", (2536.4, 4325.433333)), ("damaged", (4880.15, 8231.683333))]:
        for i, key in enumerate(("mine:pine", "mine:oak")):
            wet = case == "wet"
            damage = 30 if case == "damaged" else 0
            strength = {"dry": (3, 5), "wet": (2.25, 4), "cross": (1.2, 2), "damaged": (2.1, 3.5)}
            rows.append(dict(test=case, key=key, wet=wet, axis=int(case == "cross"), damage=damage,
                             finish=1, mass_kg=((144, 216) if wet else (120, 180))[i],
                             strength_pa=strength[case][i]*1e6, failure_n=limits[i],
                             split_n=(int(limits[i]/100)+1)*100, cells=[64, 64], drop_mm=[901, 902]))
    return dict(trial="timber", solver="JoltPhysicsDirectSpaceState3D", failed=False, rows=rows)


class TimberReport(unittest.TestCase):
    def test_rejects_wrong_species_state_mass_load_or_handoff(self):
        self.assertEqual(validate(replay()), [7300, 12200, 5200, 9400, 2600, 4400, 4900, 8300])
        for key, wrong in (("mass_kg", 180), ("wet", False), ("key", "mine:pine"),
                           ("split_n", 9300), ("axis", 1), ("damage", 30),
                           ("cells", [65, 63]), ("drop_mm", [900, 0])):
            data = replay()
            data["rows"][3][key] = wrong
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(data)
