"""An integer 1D gate test for transport accounting and active-face scheduling."""
from dataclasses import dataclass
from typing import NamedTuple

# Each 100 mm x 1 m column stores tenths of a millimetre of bulk height.
# One unit occupies 10 ml. A grain bed at 60% solid fraction contains 6 ml
# of solids per unit. Water completely covers the bed in the submerged case.
COLUMNS = 32
INITIAL = (6000,)*8 + (0,)*(COLUMNS-8)
HEAD = 8000


@dataclass(frozen=True)
class Case:
    name: str
    threshold: int
    grain_ml: int
    submerged: bool


CASES = (
    Case("water", 0, 0, False),
    Case("dry", 600, 6, False),
    Case("submerged", 600, 6, True),
)


class State(NamedTuple):
    height: tuple
    water: tuple


def initial(case):
    if case.submerged:
        water = tuple(10*HEAD - case.grain_ml*h for h in INITIAL)
    else:
        water = tuple(0 if case.grain_ml else 10*h for h in INITIAL)
    return State(INITIAL, water)


def step(case, state, faces):
    h, water = state
    after = list(h)
    liquid = list(water)
    awake = set()
    for i in faces:
        delta = h[i] - h[i+1]
        amount = (max(0, abs(delta)-case.threshold)+2)//4
        if not amount:
            continue
        moved = amount if delta > 0 else -amount
        after[i] -= moved
        after[i+1] += moved
        # The submerged control enforces a level surface by an exact
        # counterflow. It has no pore pressure or drag dynamics.
        if case.submerged:
            flow = -moved*case.grain_ml
        elif case.grain_ml:
            flow = 0
        else:
            flow = moved*10
        liquid[i] -= flow
        liquid[i+1] += flow
        awake.update(j for j in (i-1, i, i+1) if 0 <= j < COLUMNS-1)
    return State(tuple(after), tuple(liquid)), awake


def run(case):
    start = initial(case)
    reference = sparse = start
    all_faces = range(COLUMNS-1)
    awake = set(all_faces)
    checked = 0
    for tick in range(1, 20001):
        checked += len(awake)
        reference, _ = step(case, reference, all_faces)
        sparse, awake = step(case, sparse, sorted(awake, reverse=True))
        if sparse != reference:
            raise ValueError(f"{case.name} step {tick} diverged")
        h, water = sparse
        if min(h) < 0 or min(water) < 0 or sum(h) != sum(INITIAL) or sum(water) != sum(start.water):
            raise ValueError("unbalanced inventory")
        if case.submerged and any(w+case.grain_ml*d != HEAD*10 for d, w in zip(h, water)):
            raise ValueError("unbalanced displacement")
        if not awake:
            if max(abs(h[i]-h[i+1]) for i in all_faces) > case.threshold+1:
                raise ValueError("premature sleep")
            return dict(case=case.name, steps=tick, dense_faces=tick*len(all_faces),
                        active_faces=checked, solid_ml=sum(h)*case.grain_ml,
                        water_ml=sum(water), extent_mm=100*(1+max(i for i, d in enumerate(h) if d)),
                        relief_mm=round((max(h)-min(h))/10, 1))
    raise ValueError("gate did not settle")


if __name__ == "__main__":
    import csv
    import sys

    rows = [run(case) for case in CASES]
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
