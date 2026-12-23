"""Compare periodic, disabled and adaptive exploration with the same forecast."""
from functools import partial

import gallery
from endurance_lab import install, receive, validate

if __name__ == "__main__":
    gallery.suite(__doc__, ("probes",), 360, install, "org.rivenfjord.probes", ["--endurance-lab"],
                  "Probe Lab", partial(validate, trial="probes"), timeout=480, configurable_port=True,
                  render_all=True, quit_after=None, receiver=receive)
