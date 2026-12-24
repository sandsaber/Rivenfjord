"""Policy order, queue measurements and identical comparison windows."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from flow_lab import ORDER, subset, validate
    from flow_report import arrivals, first_five, movement, reversals


class CrowdFlow(unittest.TestCase):
    def test_adjacent_pairs_alternate(self):
        runs = [dict(spec=spec,balanced=policy) for spec,policy in ORDER]
        data = dict(trial="flow",runs=runs)
        self.assertEqual([r["spec"] for r in subset(data,True)["runs"]],
                         [r["spec"] for r in subset(data,False)["runs"]])
        self.assertEqual([r["balanced"] for r in runs[:4]],[False,True,True,False])
        runs.reverse()
        with self.assertRaisesRegex(ValueError,"order"):
            validate(data)

    def test_exits_do_not_count_as_extra_moves(self):
        path = [[row*21,row*21+1] for row in range(10,0,-1)]
        path.extend([[0,22],[-1,1]])
        self.assertEqual(movement(path),[20,2,1])
        self.assertEqual(arrivals(path),[5.0,5.5])

    def test_reversals_exclude_waits_and_departures(self):
        self.assertEqual(reversals([[23,24],[44,24],[44,3],[23,-1],[2,-1]]),1)

    def test_tail_does_not_inflate_initial_throughput(self):
        self.assertEqual(first_five([20000]*250+[10000]*500),[50.0,20.0])
        with self.assertRaisesRegex(ValueError,"short"):
            first_five([20000]*249)
