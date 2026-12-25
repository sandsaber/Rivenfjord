"""Compare resampling all castle contacts with staging the edited neighbours."""
import gallery
import rockfall
from rockfall_report import require

TRIALS = ("full", "restore")
PACKAGE = "org.rivenfjord.contacts"


def install(demo):
    scene = demo/"tools/portability.tscn"
    scene.write_text(scene.read_text().replace("portability.gd", "contact_replay.gd"))
    rockfall.configure_scene(demo, "res://tools/portability.tscn")


def validate(data):
    dynamic = data["trial"] == "restore"
    require(not data["failed"] and data["restored"] == dynamic, "contact or restore failed")
    require((data["nodes"], data["links"]) == (189, 199), "wrong castle")
    require(len(data["events"]) == 4 and len(data["drop"]) == 120, "missing steps")
    require(len(data["contacts"]) == 4, "incomplete contact trace")
    previous = None
    for i, (name, links, samples, solid, waves) in enumerate(data["events"]):
        active = set(map(tuple, data["contacts"][i]))
        require(len(active) == links and (previous is None or active < previous), "unstable link IDs")
        previous = active
        require(name == f"RavenStave{i}" and links == 198-i and solid > 0, "wrong contact")
        require(samples == (2 if dynamic else 209), "wrong measurement set")
        require(waves == ([["RavenEaves"], ["RavenSpire"]] if i == 3 else []), "wrong release")
    require(not any(data["drop"][:70]) and data["drop"][70] > 0 and data["drop"][-1] > 2000,
            "wrong motion")
    return data["trial"], data["drop"][-1]


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, 240, install, PACKAGE, ["--contact-replay"],
                  "Rivenfjord E3", validate, timeout=180, configurable_port=True,
                  render_all=True, quit_after=5000)
