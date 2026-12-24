"""Run adjacent control and forecast trips in alternating order on the same plaza."""
import gallery
from nav_lab import CASES, SAMPLES, install, validate as validate_routes
from rockfall_report import require

PACKAGE = "org.rivenfjord.flow"
ORDER = [(spec,policy) for i,spec in enumerate(CASES) for policy in (bool(i%2),not bool(i%2))]


def subset(data,balanced):
    return dict(data,trial="routes",runs=[r for r in data["runs"] if r["balanced"]==balanced])


def validate(data):
    require(data["trial"]=="flow" and [(row["spec"],row["balanced"]) for row in data["runs"]]==ORDER,
            "missing or reordered policy pair")
    return [validate_routes(subset(data,policy)) for policy in (False,True)]


if __name__=="__main__":
    gallery.suite(__doc__,("flow",),len(CASES)*SAMPLES*2,install,PACKAGE,["--compare-flow"],
                  "Crowd forecast",validate,timeout=600,configurable_port=True,render_all=True,
                  quit_after=None)
