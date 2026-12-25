from collections import Counter
import csv
from pathlib import Path
import re
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from consolidation_report import DEVICES, METRICS, measures, summarize

RESEARCH = Path(__file__).resolve().parents[3]/"research"


class Consolidation(unittest.TestCase):
    def test_every_study_names_a_consumer_and_scope(self):
        rows = [line for line in (RESEARCH/"ADOPTION.md").read_text().splitlines() if line.startswith("| [")]
        registered = []
        for line in rows:
            study, consumer = re.findall(r"\]\(([^)]+)\)", line)
            self.assertRegex(line.split("|")[2].strip(), r"^(Default|Option|Scene|Trial|Evidence)$")
            registered.append(study)
            self.assertTrue((RESEARCH/consumer).is_file(), consumer)
        self.assertCountEqual(registered, [p.relative_to(RESEARCH).as_posix()
                                           for p in RESEARCH.glob("*/README.md")])

    def test_pairing_uses_policy_even_in_reversed_runs(self):
        a = [1, [(20, 40), (10, 15)], (70, [])]
        b = [0, [(5, 15), (10, 20)], (60, [])]
        for pair in [[a, b], [b, a]]:
            self.assertEqual(measures(pair), [(30, 15), (55, 35), (70, 60)])
        with self.assertRaises(ValueError):
            summarize([(10, 5)]*11)

    def test_published_pairs_reproduce_every_decision(self):
        def read(name):
            with (RESEARCH/"stage-a"/(name+".csv")).open() as f:
                return list(csv.DictReader(f))

        pairs = read("pairs")
        summary = read("summary")
        self.assertEqual(len(pairs), 12*len(DEVICES)*len(METRICS))
        self.assertCountEqual([(r["device"], r["metric"]) for r in summary],
                              [(d, m) for d in DEVICES for m in METRICS])
        for row in summary:
            group = [p for p in pairs if p["device"] == row["device"] and p["metric"] == row["metric"]]
            self.assertEqual(Counter(p["first"] for p in group), {"reference": 6, "default": 6})
            self.assertEqual(len({(p["launch"], p["group"]) for p in group}), 12)
            actual = summarize([(int(p["reference_us"]), int(p["default_us"])) for p in group])
            self.assertEqual(actual, [float(row[k]) for k in (
                "reference_median_us", "default_median_us", "paired_saving_pct", "wins")])
