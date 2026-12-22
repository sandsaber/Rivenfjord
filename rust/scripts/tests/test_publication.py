"""Contract of the optional district publication schedule."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from publication_report import timeline


def fixture(delay=12):
    contacts = ["NorthWall1", "Beacon", "NorthFoot0", "Raven"]
    requests = [100, 171, 239, 290]
    data = dict(delay=delay, hits=[], publications=[], releases=[], peak_catch_up_us=0, timeouts=0)
    for name, tick in zip(contacts, requests):
        data["hits"].append(dict(after_frame=tick-1, points=[dict(member=name)]))
        members = [name, "RavenSpire"] if name == "Raven" else [name]
        commit = tick+(delay or 3)
        data["publications"].append(dict(ready=tick+2, commit=commit, members=members, roots=[name],
                                         requests={name: tick}, target=commit if delay else None, catch_up_us=0))
        data["releases"].extend([commit-1, member, 1, 1, 0] for member in members)
    return data


class Schedule(unittest.TestCase):
    def test_deadlines_ignore_worker_speed(self):
        data = fixture()
        before = timeline(data)
        data["publications"][2]["ready"] += 8
        after = timeline(data)
        self.assertEqual(before["group_hash"], after["group_hash"])
        self.assertFalse(after["late"])

    def test_newest_input_and_one_group_per_tick(self):
        data = fixture()
        group = data["publications"][0]
        group["requests"]["Other"] = 102
        group["members"].append("Other")
        group["roots"].append("Other")
        with self.assertRaisesRegex(ValueError, "wrong target"):
            timeline(data)
        group.update(target=114, commit=114)
        data["releases"][0][0] = 113
        data["publications"].insert(1, dict(roots=[], members=["Roof"], requests={}, ready=114,
                                            commit=115, target=115, catch_up_us=0))
        self.assertFalse(timeline(data)["late"])

    def test_delayed_work_stays_visible(self):
        data = fixture()
        group = data["publications"][2]
        group.update(ready=253, commit=254, catch_up_us=5500)
        data["releases"][2][0] = 253
        report = timeline(data)
        self.assertEqual(report["late"][0]["missed_by"], 3)
        self.assertEqual(report["extra_us"], 5500)

    def test_early_and_partial_activation_fail(self):
        data = fixture()
        data["publications"][0]["commit"] -= 1
        with self.assertRaisesRegex(ValueError, "early"):
            timeline(data)
        data = fixture()
        data["releases"][-1][0] += 1
        with self.assertRaisesRegex(ValueError, "outside"):
            timeline(data)

    def test_normal_path_never_waits(self):
        data = fixture(0)
        self.assertEqual(timeline(data)["extra_us"], 0)
        data["publications"][0]["catch_up_us"] = 10
        with self.assertRaisesRegex(ValueError, "unexpected preparation"):
            timeline(data)

    def test_distinct_targets_only_cover_the_original_request(self):
        data = fixture(0)
        data["offsets"] = [8, 14, 34, 22]
        for group, lag in zip(data["publications"], data["offsets"]):
            tick = max(group["requests"].values()) + lag
            group.update(commit=tick, target=tick)
            for event in data["releases"]:
                if event[1] in group["members"]:
                    event[0] = tick - 1
        data["publications"].append(dict(roots=["Beacon"], members=["Beacon"],
            requests={"Beacon": 320}, ready=322, commit=323, target=None, catch_up_us=0))
        result = timeline(data)
        self.assertEqual([row["commit"] for row in result["direct"].values()], [108, 185, 273, 312])
        self.assertFalse(result["late"])

    def test_device_traces_preserve_activation_and_late_groups(self):
        import json
        import zipfile
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/publication-91a/traces.zip"
        with zipfile.ZipFile(archive) as source:
            for device in ("Mac", "A16"):
                for workers in (1, 4):
                    trace = json.loads(source.read(f"{device}-plan-{workers}/trace.json"))
                    summary = timeline(trace)
                    self.assertFalse(summary["late"])
                    self.assertEqual([r["commit"] for r in summary["direct"].values()], [108, 185, 273, 312])
            slow = json.loads(source.read("A16-12-4/trace.json"))
            self.assertEqual(timeline(slow)["late"][0]["missed_by"], 3)
