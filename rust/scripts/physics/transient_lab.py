"""Compare independent, retained and transient change readers on the same scenes."""
import sys

import gallery
from grouping_lab import validate as validate_group
from rockfall import configure_scene

PACKAGE = "org.rivenfjord.transient"
MODES = ("independent", "retained", "transient")
ARMS = "ACT"


def install(demo):
    configure_scene(demo, "res://tools/transient_lab.tscn")


def settled_install(demo):
    install(demo)
    with (demo/"tools/transient_lab.tscn").open("a") as out:
        out.write("settle_capture = true\n")


def validate(data):
    return validate_group(data, modes=MODES, transient=True)


if __name__ == "__main__":
    # Two independent timing processes cover all six orders twice.
    # Capture uses a fresh process for each of the three policies.
    trials = MODES if "--film" in sys.argv else MODES[:2]
    installer = install
    if "--settle-capture" in sys.argv:
        sys.argv.remove("--settle-capture")
        if "--export" not in sys.argv and "--film" not in sys.argv:
            raise SystemExit("--settle-capture requires --export or --film")
        installer = settled_install
    gallery.suite(__doc__, trials, 288, installer, PACKAGE, ["--transient-lab"],
                  "Transient edits", validate, timeout=600, configurable_port=True, render_all=True,
                  quit_after=60000)
