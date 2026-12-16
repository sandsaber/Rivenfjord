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

    def test_a_frame_cap_makes_a_lane_of_its_own(self):
        # A capped trial measures latency: it never averages with uncapped ones.
        first = self.write("capped-a.json", max_fps=60)
        second = self.write("capped-b.json", max_fps=60, average_fps=60.0)
        groups, identity = plotter.read([first, second])
        self.assertEqual(identity, ("Test GPU", "4.7.1", False, 0))
        ((key, records),) = groups.items()
        self.assertEqual((key[4], key[6]), (60, 60))
        self.assertEqual(len(records), 2)
        self.assertIn("60 FPS cap", plotter.title(key))
        self.assertNotIn("cap", plotter.title(key[:6] + (0,)))
        self.assertEqual(plotter.read([self.write("plain.json")])[0].popitem()[0][6], 0)
        with self.assertRaisesRegex(ValueError, "one frame cap"):
            plotter.read([first, self.root / "plain.json"])
        for cap in (59.5, -1, "60", None):
            path = self.root / f"cap-{cap}.json"
            path.write_text(json.dumps({"max_fps": cap, "average_fps": 1}), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "whole-number frame cap"):
                plotter.read([path])

    def test_latency_columns_come_from_the_timings(self):
        report = self.write("edit.json", scenario="edit", mode="smooth", success=True,
                            timings_ms={"edit_to_next_frame": {"p50_p95_p99_p999_max": [20.0, 30.0, 40.0, 50.0, 60.0]},
                                        "edit_to_collider": {"p50_p95_p99_p999_max": [35.0, 36.0, 40.0, 50.0, 60.0]},
                                        "collapse_to_idle": {"p50_p95_p99_p999_max": [800.0] * 5}})
        ((_, records),) = plotter.read([report])[0].items()
        self.assertEqual((records[0]["next_p50"], records[0]["next_p95"], records[0]["settle_p50"]),
                         (20.0, 30.0, 800.0))
        # A stroke is seen before its collider is built; the two are kept apart.
        self.assertEqual((records[0]["collide_p50"], records[0]["collide_p95"]), (35.0, 36.0))

    def test_broken_timing_lists_are_rejected(self):
        # A short or corrupt list would print as a blank cell or as a number.
        for name, values in (("edit_to_next_frame", [20.0, 30.0]),
                             ("edit_to_collider", [float("nan"), 30.0, 40.0, 50.0, 60.0]),
                             ("edit_to_publish", [-5.0, 30.0, 40.0, 50.0, 60.0]),
                             ("collapse_to_idle", [800.0] * 4),
                             ("edit_to_publish", "16.6")):
            report = self.write("broken.json", scenario="edit", mode="smooth", success=True,
                                timings_ms={name: {"p50_p95_p99_p999_max": values}})
            with self.subTest(name=name, values=values), self.assertRaisesRegex(ValueError, f"five finite {name}"):
                plotter.read([report])

    def test_a_collider_before_the_next_frame_is_rejected(self):
        # The actor is at rest no earlier than the update after its publication.
        timing = {"edit_to_next_frame": {"p50_p95_p99_p999_max": [33.0, 34.0, 40.0, 50.0, 60.0]},
                  "edit_to_collider": {"p50_p95_p99_p999_max": [16.6, 34.0, 40.0, 50.0, 60.0]}}
        report = self.write("order.json", scenario="edit", mode="smooth", success=True, timings_ms=timing)
        with self.assertRaisesRegex(ValueError, "edit_to_collider before edit_to_next_frame"):
            plotter.read([report])
        # Equal is the cut whose colliders are built inside its frame interval.
        timing["edit_to_collider"]["p50_p95_p99_p999_max"][0] = 33.0
        report = self.write("order.json", scenario="edit", mode="smooth", success=True, timings_ms=timing)
        ((_, records),) = plotter.read([report])[0].items()
        self.assertEqual(records[0]["collide_p50"], 33.0)

    def test_a_timing_of_some_trials_only_is_rejected(self):
        # The median of the one trial that carries a timing would pass for the lane's value.
        five = {"p50_p95_p99_p999_max": [16.6] * 5}
        first = self.write("one.json", scenario="edit", mode="smooth", success=True,
                           timings_ms={"edit_to_next_frame": five, "edit_to_collider": five})
        second = self.write("two.json", scenario="edit", mode="smooth", success=True,
                            timings_ms={"edit_to_next_frame": five})
        with self.assertRaisesRegex(ValueError, "carries edit_to_collider in some trials only"):
            plotter.read([first, second])
        # Trials that all lack a timing are a workload without it.
        third = self.write("three.json", scenario="edit", mode="smooth", success=True, timings_ms={})
        fourth = self.write("four.json", scenario="edit", mode="smooth", success=True)
        ((_, records),) = plotter.read([third, fourth])[0].items()
        self.assertEqual((records[0]["next_p50"], records[0]["collide_p50"]), (None, None))

    def test_the_report_names_the_collider_latency_for_what_it_is(self):
        # The column is the request to the actor at rest, not the time its colliders took.
        five = {"p50_p95_p99_p999_max": [16.6] * 5}
        after = self.write("edit.json", scenario="edit", mode="smooth", success=True,
                           timings_ms={"edit_to_next_frame": five, "edit_to_collider": five})
        out = self.root / "out"
        with patch.object(sys, "argv", ["plot-coast.py", "--after", str(after), "--output", str(out)]):
            plotter.main()
        report = (out / "report.md").read_text(encoding="utf-8")
        self.assertIn("To collider p50 ms", report)
        self.assertNotIn("Collider p50 ms", report)
        self.assertIn("first update with the actor at rest", report)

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
