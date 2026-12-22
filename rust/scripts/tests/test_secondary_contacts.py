"""Accounting and collision isolation for the recorded Jolt probes."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from secondary_contacts import compare, reconcile


class SecondaryContacts(unittest.TestCase):
    def setUp(self):
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/contacts-91c/traces.zip"
        with zipfile.ZipFile(archive) as source:
            self.data = {name.split("/")[0]: json.loads(source.read(name)) for name in source.namelist()}

    def test_device_runs_account_for_every_candidate(self):
        rows = compare(self.data)["trials"]
        for device in ("Mac", "A16"):
            self.assertEqual(rows[device+"-base"]["filtered_pairs"], 0)
            self.assertEqual(rows[device+"-rank"]["filtered_pairs"], 0)
            self.assertEqual(rows[device+"-filter"]["pieces"], 20)
        self.assertIn("final displacement under 1 m", rows["Mac-base"]["failures"])

    def test_rejects_missing_repeated_or_misattributed_outcomes(self):
        sample = self.data["Mac-base"]
        events = sample["contact_log"]["events"]
        end = events.pop()
        with self.assertRaisesRegex(ValueError, "missing contact"):
            reconcile(sample)
        events.extend([end, end])
        with self.assertRaisesRegex(ValueError, "unmatched outcome"):
            reconcile(sample)
        events.pop()
        end[2] = "Other"
        with self.assertRaisesRegex(ValueError, "unmatched outcome"):
            reconcile(sample)

    def test_visibility_filter_and_overflow(self):
        sample = self.data["A16-filter"]
        sample["contact_log"]["dropped"] = 1
        with self.assertRaisesRegex(ValueError, "overflow"):
            reconcile(sample)
        sample["contact_log"]["dropped"] = 0
        sample["pair_probe"]["crossed"][1] = True
        with self.assertRaisesRegex(ValueError, "collision filter"):
            reconcile(sample)

    def test_cannot_relabel_an_unfiltered_film(self):
        self.data["Mac-rank"]["filter_chips"] = True
        with self.assertRaisesRegex(ValueError, "wrong mode"):
            compare(self.data)
