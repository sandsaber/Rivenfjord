"""Count changed oriented unit faces on the R&D 4.2 rail wall, outside timing."""
from itertools import product


def faces(solid):
    result = set()
    for cell in solid:
        for axis, step in product(range(3), (-1, 1)):
            neighbour = list(cell)
            neighbour[axis] += step
            if tuple(neighbour) not in solid:
                result.add((cell, axis, step))
    return result


def compare():
    wall = set(product(range(8, 24), range(12), (15, 16)))
    first = set(product(range(13, 19), range(6), [15]))
    second = set(product(range(14, 18), range(5), [15, 16]))
    scattered = set(product(range(9, 21, 2), range(0, 12, 2), [15]))
    open_wall = wall-first-second
    for name, old, new in [
        ("first cut", wall, wall-first),
        ("scattered control", wall, wall-scattered),
        ("second cut", wall-first, open_wall),
        ("repeat", open_wall, open_wall-second),
        ("repair", open_wall, open_wall | {(15, 2, 16)}),
    ]:
        before, after = faces(old), faces(new)
        yield name, len(old ^ new), len(before-after), len(after-before), len(before ^ after)


if __name__ == "__main__":
    print("operation,changed_cells,lost_faces,new_faces,changed_faces")
    for row in compare():
        print(*row, sep=",")
