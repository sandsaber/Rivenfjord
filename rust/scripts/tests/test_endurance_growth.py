"""Verdict of the sixth product goal on synthetic endurance reports. These tests never render."""
from contextlib import redirect_stdout
import importlib.util
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

script = Path(__file__).resolve().parents[1] / "endurance-growth.py"


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, script.with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


growth = load_script("endurance-growth")

MIB = 2 ** 20


def report(circuits=8, rss_growth_mib=0.0, objects_growth=0, video=True, **overrides):
    """A report in the schema of coast_bench_metrics.gd: one sample every half
    second, the levels of circuit k (0-based) grown by what came after the third."""
    rows = []
    t = 0.0
    while t <= circuits * 30.0 + 0.6:
        circuit = min(int(t // 30.0), circuits)
        wobble = (len(rows) % 7) - 3
        later = max(0, circuit - 3)
        row = {
            "s": round(t, 3), "phase": "start" if not rows else ("edit" if t % 30.0 < 6 else "stream"),
            "resident_blocks": 1988 + wobble, "mesh_blocks": 760 + wobble,
            "rss_bytes": int((700.0 + rss_growth_mib * later + wobble * 0.3) * MIB),
            "objects": 5500 + wobble + objects_growth * later, "orphans": abs(wobble) % 3,
            "physics_active": int(len(rows) % 5 == 0),
            "loads": 1200 + int(t * 2), "unloads": 1180 + int(t * 2), "meshes": 600 + int(t),
        }
        if video:
            row["video_bytes"] = int((112.0 + wobble * 0.5) * MIB)
        rows.append(row)
        t = round(len(rows) * 0.5, 3)
    data = {
        "scenario": "endurance", "mode": "smooth", "success": True, "failure": "",
        "software_renderer": False, "adapter": "Test GPU", "godot": "4.8.stable",
        "requested_seconds": circuits * 30.0, "warmup_seconds": 2.0, "wall_seconds": circuits * 30.0 + 0.3,
        "frames": 36000 * circuits, "drawn": 36000 * circuits, "gpu_samples": 36000 * circuits,
        "work": {"cuts": 9 * circuits, "repairs": 8 * circuits, "completed_circuits": circuits},
        "run": {"godot_process_check": True, "label": "synthetic", "watch_amdgpu": False},
        "samples": rows,
    }
    data.update(overrides)
    return data


def judge(data, *options):
    """The script's exit code and output on one report."""
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "endurance.json"
        path.write_text(json.dumps(data), encoding="utf-8")
        out = io.StringIO()
        with patch.object(sys, "argv", ["endurance-growth.py", *options, str(path)]), redirect_stdout(out):
            code = growth.main()
    return code, out.getvalue()


class EnduranceGrowth(unittest.TestCase):
    def test_a_flat_report_passes(self):
        code, out = judge(report())
        self.assertEqual(code, 0, out)
        self.assertIn("PASS", out)
        # One row per completed circuit, at the same point of each.
        self.assertEqual(sum(line.startswith(f"  {index:>4} ") for line in out.splitlines()
                             for index in range(1, 9)), 8)

    def test_a_report_without_video_memory_is_judged_without_it(self):
        code, out = judge(report(video=False))
        self.assertEqual(code, 0, out)
        self.assertIn("video memory", out)

    def test_memory_or_objects_that_rise_fail_the_goal(self):
        code, out = judge(report(rss_growth_mib=10.0))
        self.assertEqual(code, 1, out)
        self.assertIn("RISE", out)
        self.assertIn("- RSS: circuit", out)
        code, out = judge(report(objects_growth=40))
        self.assertEqual(code, 1, out)
        self.assertIn("- objects: circuit", out)

    def test_what_cannot_be_judged_exits_two(self):
        for name, data in (("three circuits", report(circuits=3)),
                           ("a failed trial", report(success=False, failure="stalled")),
                           ("another workload", report(scenario="edit")),
                           ("no process check", report(run={"godot_process_check": False}))):
            with self.subTest(name):
                code, out = judge(data)
                self.assertEqual(code, 2, out)
                self.assertIn("CANNOT JUDGE", out)
        # A run without the process check can be looked at, not established.
        code, out = judge(report(run={"godot_process_check": False}), "--allow-unchecked")
        self.assertEqual(code, 0, out)

    def test_tolerances_are_floors_and_a_share_of_the_reference(self):
        rising = report(rss_growth_mib=20.0)
        code, out = judge(rising)
        self.assertEqual(code, 1, out)  # 16 MiB and 1% of 700 MiB: 23 MiB
        code, out = judge(rising, "--rss-floor-mib", "100")
        self.assertEqual(code, 0, out)
        code, out = judge(rising, "--rel-pct", "100")
        self.assertEqual(code, 0, out)
        # A percent is a percent: one is the default share.
        code, out = judge(rising, "--rel-pct", "1")
        self.assertEqual(code, 1, out)


if __name__ == "__main__":
    unittest.main()
