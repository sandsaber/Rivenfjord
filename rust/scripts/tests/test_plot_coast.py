"""Report grouping and validation regressions. These tests never render."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch


script = Path(__file__).resolve().parents[1] / "plot-coast.py"


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, script.with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


with patch.object(sys, "path", [str(script.parent), *sys.path]):
    plotter = load_script("plot-coast")


class PlotterReading(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)

    def write(self, name, run=None, **overrides):
        report = {
            "saved": True, "adapter": "Test GPU", "godot": "4.7.1", "viewport": "1920x1080",
            "frames": 100, "gpu_samples": 100, "drawn": 100, "average_fps": 60.0,
            "wall_seconds": 60.06, "startup_ms": 480.0, "lowest_rolling_1s_fps": 55.0,
            "frame_ms_p50_p95_p99_p999_max": [10.0, 11.0, 12.0, 13.0, 14.0],
            "gpu_ms_p50_p95_p99_p999_max": [8.0, 9.0, 10.0, 11.0, 12.0],
            "run": {"label": "before", "args": ["--resolution", "1920x1080", "--disable-vsync",
                                                "--max-fps", "0", "--", "--stress", "--seconds=60"]},
        }
        if run is not None:
            report["run"] = run
        report.update(overrides)
        target = self.root / name
        target.write_text(json.dumps(report), encoding="utf-8")
        return target

    def test_legacy_reports_group_by_the_requested_duration(self):
        # Measured wall times straddling a 0.1 s boundary must not split the lane.
        first = self.write("before.json", wall_seconds=60.06)
        second = self.write("after.json", wall_seconds=60.01)
        groups, _ = plotter.read([first, second])
        self.assertEqual(len(groups), 1)
        ((key, records),) = groups.items()
        self.assertEqual(key[4], 60)
        self.assertEqual(len(records), 2)

    def test_legacy_report_without_arguments_keeps_the_measured_fallback(self):
        path = self.write("orphan.json", run={"label": "before"})
        groups, _ = plotter.read([path])
        ((key, _),) = groups.items()
        self.assertEqual(key[4], 60.1)

    def test_short_or_non_numeric_percentile_lists_are_rejected(self):
        for override in ({"frame_ms_p50_p95_p99_p999_max": [1.0, 2.0]},
                         {"gpu_ms_p50_p95_p99_p999_max": [1.0, 2.0]},
                         {"frame_ms_p50_p95_p99_p999_max": "n/a"},
                         {"frame_ms_p50_p95_p99_p999_max": [1.0, 2.0, 3.0, 4.0, "x"]}):
            with self.subTest(override=override), self.assertRaisesRegex(ValueError, "five finite"):
                plotter.read([self.write("broken.json", **override)])

    def test_missing_required_scalars_are_rejected(self):
        for dropped in ("startup_ms", "lowest_rolling_1s_fps"):
            target = self.write("dropped.json")
            report = json.loads(target.read_text())
            del report[dropped]
            target.write_text(json.dumps(report), encoding="utf-8")
            with self.subTest(dropped=dropped), self.assertRaisesRegex(ValueError, f"lacks {dropped}"):
                plotter.read([target])

    def test_the_process_filter_count_is_part_of_the_identity(self):
        base = {"label": "before", "args": ["--seconds=60"]}
        first = self.write("one.json", run={**base, "extra_process_checks": 0})
        second = self.write("two.json", run={**base, "extra_process_checks": 1})
        with self.assertRaisesRegex(ValueError, "process filter count"):
            plotter.read([first, second])
        third = self.write("three.json", run={**base, "extra_process_checks": 1})
        _, identity = plotter.read([second, third])
        self.assertEqual(identity, ("Test GPU", "4.7.1", False, 1))

    def test_incomplete_batches_are_rejected(self):
        batch = {"label": "after", "batch_id": "d4e5", "planned_trials": 2, "args": ["--seconds=60"]}
        first = self.write("one.json", run=dict(batch))
        second = self.write("two.json", run=dict(batch))
        groups, _ = plotter.read([first, second])
        self.assertEqual(len(groups), 1)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            plotter.read([first])


if __name__ == "__main__":
    unittest.main()
