"""Compare rectangular pine and oak beams under the same point load."""
import math

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.timber"
CASES = ("dry", "wet", "cross", "damaged")
STEPS = 198


def install(demo):
    configure_scene(demo, "res://tools/timber_lab.tscn")
    preset = demo/"export_presets.cfg"
    preset.write_text(preset.read_text().replace('include_filter="i18n/OFL.txt"',
                                                 'include_filter="i18n/OFL.txt,mine/timber.json"'))


def validate(data):
    require(data["trial"] == "timber" and not data["failed"]
            and data["solver"] == "JoltPhysicsDirectSpaceState3D" and len(data["rows"]) == 8,
            "incomplete timber run")
    for n, row in enumerate(data["rows"]):
        case = CASES[n//2]
        oak = n % 2
        wet = case == "wet"
        cross = case == "cross"
        damage = 30 if case == "damaged" else 0
        mass = (120, 180)[oak]*(1.2 if wet else 1)
        strength = ((1.2e6, 2e6) if cross else (3e6, 5e6))[oak]
        strength *= ((.75, .8)[oak] if wet else 1)*(1-damage/100)
        # 4 m span, square 250 mm section. Include the distributed dead load.
        limit = strength/384 - mass*9.81/2
        require(row["key"] == ("mine:pine", "mine:oak")[oak] and row["test"] == case
                and row["damage"] == damage and row["finish"] == 1
                and row["wet"] == wet and row["axis"] == int(cross), "condition mismatch")
        require(math.isclose(row["mass_kg"], mass) and math.isclose(row["strength_pa"], strength)
                and abs(row["failure_n"]-limit) < .001 and row["split_n"] == math.ceil(limit/100)*100,
                "unexpected failure load")
        require(row["cells"] == [64, 64] and len(row["drop_mm"]) == 2 and min(row["drop_mm"]) > 200,
                "missing crop or fall")
    return [r["split_n"] for r in data["rows"]]


if __name__ == "__main__":
    gallery.suite(__doc__, ("timber",), 2*STEPS*len(CASES)//3, install, PACKAGE,
                  ["--timber-lab"], "Timber test", validate, timeout=180, configurable_port=True,
                  render_all=True, quit_after=3000)
