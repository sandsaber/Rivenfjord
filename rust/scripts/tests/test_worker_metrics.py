"""Small counter fixtures exercise accounting independently of renderer data."""
import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    from coast_workers import COLUMNS, TOTALS, worker_columns


def window():
    start = dict.fromkeys(TOTALS, 0)
    start.update(threads=4, completed=5, submitted=6, running=1, queued=0, input_bytes=2048,
                 peak_running=4, peak_queued=10, peak_input_bytes=16384,
                 pending_mesh_bytes=1024, peak_pending_mesh_bytes=4096, produced_mesh_bytes=1024)
    end = dict(start, completed=7, submitted=7, running=0, input_bytes=0,
               pending_mesh_bytes=0, taken_mesh_bytes=3072, discarded_mesh_bytes=1024,
               produced_mesh_bytes=4096, queue_wait_us=12, execution_us=160)
    delta = {key: end[key] - start[key] for key in TOTALS}
    return {"wall_seconds": 2, "samples": [{"destruction": copy.deepcopy(start)}],
            "destruction": {"start": start, "end": end, "delta": delta,
                            "jobs_per_second": 1, "mesh_bytes_per_second": 1536,
                            "mean_queue_wait_us": 6, "mean_execution_us": 80}}


class ObjectWorkerMetrics(unittest.TestCase):
    def test_in_flight_work_at_start_and_discarded_bytes(self):
        row = worker_columns(window())
        self.assertEqual(row.keys(), COLUMNS.keys())
        self.assertEqual(row["object_jobs_s"], 1)
        self.assertEqual(row["object_queue_peak"], 10)
        self.assertEqual(row["object_wait_us"], 6)
        self.assertEqual(row["object_taken_mib_s"], 1536 / 2**20)
        self.assertEqual(row["object_discarded_mib"], 1024 / 2**20)

    def test_older_reports_and_idle_windows(self):
        self.assertEqual(worker_columns({}), {})
        data = window()
        w = data["destruction"]
        w.update(end=w["start"], delta=dict.fromkeys(TOTALS, 0), jobs_per_second=0,
                 mesh_bytes_per_second=0, mean_queue_wait_us=None, mean_execution_us=None)
        self.assertIsNone(worker_columns(data)["object_wait_us"])
        w["mean_queue_wait_us"] = 0
        with self.assertRaises(ValueError):
            worker_columns(data)

    def test_reject_invalid_queues_and_deltas(self):
        for section, key, wrong in [("start", "queued", 10), ("end", "taken_mesh_bytes", 0),
                                    ("delta", "submitted", 5), ("end", "threads", 2),
                                    ("start", "input_bytes", -1), ("start", "completed", 0.3)]:
            data = window()
            data["destruction"][section][key] = wrong
            with self.subTest(section=section, key=key), self.assertRaises(ValueError):
                worker_columns(data)
        data = window()
        data["samples"][0]["destruction"]["pending_mesh_bytes"] = 0
        with self.assertRaises(ValueError):
            worker_columns(data)

    def test_reject_worker_failures_and_bad_rates(self):
        data = window()
        for part in ["end", "delta"]:
            data["destruction"][part]["rejected_full"] = 1
        with self.assertRaises(ValueError):
            worker_columns(data)
        for rate in [float("nan"), 2, None]:
            data = window()
            data["destruction"]["jobs_per_second"] = rate
            with self.assertRaises(ValueError):
                worker_columns(data)

    def test_published_software_windows_reproduce_and_stay_out_of_gpu_reports(self):
        rust = Path(__file__).resolve().parents[2]
        docs = rust.parent / "doc/source"
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            with zipfile.ZipFile(rust / "docs/benchmarks/runtime/worker-windows.zip") as reports:
                self.assertEqual(len(reports.namelist()), 8)
                for name in reports.namelist():
                    self.assertEqual(Path(name).name, name)
                    report = reports.read(name)
                    self.assertIs(json.loads(report)["software_renderer"], True)
                    (folder / name).write_bytes(report)
            command = [sys.executable, str(rust / "scripts/report-object-workers.py"), work, work]
            subprocess.run(command, check=True)
            for reference in (docs / "measurements/worker-queues.csv", docs / "images/performance/worker-queues.svg"):
                self.assertEqual((folder / reference.name).read_bytes(), reference.read_bytes())
            plot = subprocess.run([sys.executable, str(rust / "scripts/plot-coast.py"),
                                   "--after", work, "--output", str(folder / "gpu")],
                                  capture_output=True, text=True)
            self.assertNotEqual(plot.returncode, 0)
            self.assertIn("lacks a successful uncapped render", plot.stderr)
            self.assertFalse((folder / "gpu").exists())
