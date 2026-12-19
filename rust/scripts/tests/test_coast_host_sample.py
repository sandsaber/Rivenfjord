"""The host sampler of a measurement: what it writes from the counters of the kernel."""
import importlib.util
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("coast_host_sample", SCRIPTS / "coast_host_sample.py")
sampler = importlib.util.module_from_spec(spec)
with patch.object(sys, "path", [str(SCRIPTS), *sys.path]):
    spec.loader.exec_module(sampler)

# user, nice, system, idle, iowait, irq, softirq: 1,000 + 500 + 100 jiffies of work.
FIRST = "cpu  1000 0 500 8000 40 0 100 0 0 0"


def machine(root, work):
    """A /proc whose machine counter has done `work` jiffies besides idle and iowait."""
    (root / "stat").write_text(f"intr 0\ncpu  {work} 0 500 8000 40 0 100 0 0 0\nprocs_running 3\n")
    (root / "loadavg").write_text("1.25 1.10 1.02 2/500 123\n")


class HostSample(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        machine(self.root, 1000)

    def test_busy_is_everything_but_idle_and_iowait(self):
        self.assertEqual(sampler.busy_ticks(self.root), 1600)
        self.assertEqual(sampler.load_average(self.root), "1.25")
        (self.root / "stat").write_text("cpu0 1 1 1 1\n")
        with self.assertRaisesRegex(ValueError, "no line for the machine"):
            sampler.busy_ticks(self.root)

    def test_cores_between_two_readings(self):
        # 440 jiffies in 4.4 s at 100 ticks a second is one core.
        self.assertAlmostEqual(sampler.cores(1640, 2080, 4.4, 100), 1.0)

    def test_a_row_a_second_until_the_pause_ends_the_sampling(self):
        output, clock, done = io.StringIO(), [0.0], [1000]
        pauses = iter((100, 250, None))

        def pause():
            work = next(pauses)
            if work is None:
                return False
            clock[0] += 1
            done[0] += work
            machine(self.root, done[0])
            return True

        sampler.sample(output, proc=self.root, pause=pause, ticks=100, now=lambda: clock[0])
        rows = output.getvalue().splitlines()
        self.assertEqual(rows[0], "utc,loadavg_1m,busy_cores")
        self.assertEqual([row.split(",")[1:] for row in rows[1:]], [["1.25", "1.00"], ["1.25", "2.50"]])
        self.assertEqual(len(rows), 3)


if __name__ == "__main__":
    unittest.main()
