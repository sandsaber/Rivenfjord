"""compare_upstream.py fails a build where a declaration differs. Upstream is
a small XML class here and the dump a dictionary, so the tests need no Git
object, no build and no Godot: they cover the exit status of `main`."""
import contextlib
import copy
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import types
import unittest
import xml.etree.ElementTree as ET
from unittest.mock import patch

API = Path(__file__).resolve().parents[2] / "voxel-gdext" / "api"
SCRIPT = API / "compare_upstream.py"

with patch.object(sys, "path", [str(API), *sys.path]):
    spec = importlib.util.spec_from_file_location("compare_upstream", SCRIPT)
    compare = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(compare)

FLAG = "--fail-on-differ"

# What upstream documents and registers for one class, and the dump of a port
# that matches it on every count.
UPSTREAM = """<class name="VoxelExample" inherits="Resource">
  <methods>
    <method name="carve">
      <return type="void"/>
      <param index="0" name="box" type="AABB"/>
      <param index="1" name="value" type="int"/>
    </method>
    <method name="get_size"><return type="Vector3i"/></method>
    <method name="set_channel">
      <return type="void"/>
      <param index="0" name="value" type="int"/>
    </method>
    <method name="get_channel"><return type="int"/></method>
  </methods>
  <members>
    <member name="channel" type="int" setter="set_channel" getter="get_channel" default="0"/>
  </members>
  <signals>
    <signal name="changed"><param index="0" name="area" type="AABB"/></signal>
  </signals>
  <constants>
    <constant name="MAX_SIZE" value="16"/>
  </constants>
</class>"""
REGISTRATION = {
    "VoxelExample": {
        "properties": [
            {"name": "channel", "type": "INT", "usage": "DEFAULT", "hint": "NONE", "hint_string": ""}
        ],
        "groups": [],
    }
}
MATCHING = {
    "VoxelExample": {
        "methods": {
            "carve": {"args": ["box", "value"], "arg_types": ["AABB", "int"], "return": "Nil"},
            "get_size": {"args": [], "arg_types": [], "return": "Vector3i"},
            "set_channel": {"args": ["value"], "arg_types": ["int"], "return": "Nil"},
            "get_channel": {"args": [], "arg_types": [], "return": "int"},
        },
        "properties": {"channel": "int"},
        "property_order": ["channel"],
        "property_info": {
            # STORAGE | EDITOR: what upstream's DEFAULT comes to.
            "channel": {"type": "int", "class_name": "", "hint": "NONE", "hint_string": "", "usage": 6}
        },
        "property_defaults": {"channel": "0"},
        "signals": ["changed"],
        "constants": {"MAX_SIZE": 16},
    },
    "_unregistered": [],
}

# The three differences the script counts apart from the rest: a member typed
# with a module base class, whose subclasses are siblings in the port; a typed
# array the port takes untyped; a default the port chose on purpose.
EXCEPTIONS = """
<class name="VoxelNode" inherits="Node3D">
  <members>
    <member name="generator" type="VoxelGenerator" setter="set_generator" getter="get_generator"/>
  </members>
</class>
<class name="VoxelMesher" inherits="Resource">
  <methods>
    <method name="build_mesh">
      <return type="void"/>
      <param index="0" name="materials" type="Material[]"/>
      <param index="1" name="count" type="int"/>
    </method>
  </methods>
</class>
<class name="VoxelLodTerrain" inherits="Node3D">
  <members>
    <member name="streaming_system" type="int" setter="set_streaming_system"
            getter="get_streaming_system" default="0"/>
  </members>
</class>"""
PORT = {
    "VoxelNode": {
        "methods": {
            "set_generator": {"args": ["generator"], "arg_types": ["Resource"], "return": "Nil"},
            "get_generator": {"args": [], "arg_types": [], "return": "Resource"},
        },
        "properties": {"generator": "Resource"},
        "signals": [],
        "constants": {},
    },
    "VoxelMesher": {
        "methods": {
            "build_mesh": {"args": ["materials", "count"], "arg_types": ["Array", "int"], "return": "Nil"}
        },
        "properties": {},
        "signals": [],
        "constants": {},
    },
    "VoxelLodTerrain": {
        "methods": {
            "set_streaming_system": {"args": ["value"], "arg_types": ["int"], "return": "Nil"},
            "get_streaming_system": {"args": [], "arg_types": [], "return": "int"},
        },
        "properties": {"streaming_system": "int"},
        "property_defaults": {"streaming_system": "1"},
        "signals": [],
        "constants": {},
    },
}


def edited(path, value):
    """The matching dump with the value at `path` replaced."""
    data = copy.deepcopy(MATCHING)
    node = data
    for key in path[:-1]:
        node = node[key]
    node[path[-1]] = value
    return data


def without(path):
    """The matching dump without the member at `path`."""
    data = copy.deepcopy(MATCHING)
    node = data
    for key in path[:-1]:
        node = node[key]
    del node[path[-1]]
    return data


class ExitStatus(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.dump = Path(work.name) / "api.json"

    def compare(self, dump, *arguments, classes=None, registered=REGISTRATION):
        """The exit status of `main` on `dump`, and the report it printed.
        Upstream's classes and its registration are replaced, and no commit is
        looked up."""
        self.dump.write_text(json.dumps(dump), encoding="utf-8")
        upstream = {"VoxelExample": ET.fromstring(UPSTREAM)} if classes is None else classes
        unresolved = types.SimpleNamespace(returncode=1, stdout="")
        report = io.StringIO()
        with contextlib.ExitStack() as replaced:
            replaced.enter_context(
                patch.object(sys, "argv", [str(SCRIPT), *arguments, str(self.dump)])
            )
            replaced.enter_context(patch.object(compare, "upstream_classes", return_value=upstream))
            replaced.enter_context(
                patch.object(compare, "upstream_properties", return_value=registered)
            )
            replaced.enter_context(patch.object(compare.subprocess, "run", return_value=unresolved))
            replaced.enter_context(contextlib.redirect_stdout(report))
            status = compare.main()
        return status, report.getvalue()

    def test_what_matches_exits_zero_under_every_flag(self):
        for arguments in [(), (FLAG,), ("--strict",), (FLAG, "--strict")]:
            with self.subTest(flags=arguments):
                status, report = self.compare(MATCHING, *arguments)
                self.assertEqual(status, 0, report)
                self.assertIn(
                    "missing: 0 methods, 0 properties, 0 accessors of present properties, "
                    "0 signals, 0 constants; 0 declarations differ", report)

    DIFFERENCES = {
        "argument name": (("VoxelExample", "methods", "carve", "args", 1), "amount"),
        "argument type": (("VoxelExample", "methods", "carve", "arg_types", 1), "float"),
        "return type": (("VoxelExample", "methods", "get_size", "return"), "Vector3"),
        "property type": (("VoxelExample", "properties", "channel"), "float"),
        "constant value": (("VoxelExample", "constants", "MAX_SIZE"), 32),
        "default": (("VoxelExample", "property_defaults", "channel"), "1"),
        "property usage": (("VoxelExample", "property_info", "channel", "usage"), 2),
    }

    def test_the_flag_fails_on_each_declaration_that_differs(self):
        for label, (path, value) in self.DIFFERENCES.items():
            with self.subTest(difference=label):
                dump = edited(path, value)
                status, report = self.compare(dump, FLAG)
                self.assertEqual(status, 1, report)
                self.assertIn("1 declarations differ", report)
                # The same report without a flag gates nothing; --strict fails
                # on the difference, as it did before the flag.
                self.assertEqual(self.compare(dump), (0, report))
                self.assertEqual(self.compare(dump, "--strict"), (1, report))

    MISSING = {
        "method": ("VoxelExample", "methods", "get_size"),
        "accessor": ("VoxelExample", "methods", "get_channel"),
        "property": ("VoxelExample", "properties", "channel"),
        "signal": ("VoxelExample", "signals", 0),
        "constant": ("VoxelExample", "constants", "MAX_SIZE"),
        "class": ("VoxelExample",),
    }

    def test_the_flag_allows_what_is_missing(self):
        for label, path in self.MISSING.items():
            with self.subTest(missing=label):
                status, report = self.compare(without(path), FLAG)
                self.assertEqual(status, 0, report)
                self.assertIn("0 declarations differ", report)
                self.assertEqual(self.compare(without(path), "--strict")[0], 1)

    def test_the_differences_counted_apart_do_not_fail_the_flag(self):
        classes = {root.attrib["name"]: root for root in ET.fromstring(f"<docs>{EXCEPTIONS}</docs>")}
        status, report = self.compare(PORT, FLAG, classes=classes, registered={})
        self.assertEqual(status, 0, report)
        self.assertIn("0 declarations differ, 1 take any Resource", report)

    def test_the_help_names_the_flag_verify_sh_probes_for(self):
        result = subprocess.run([sys.executable, str(SCRIPT), "--help"],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(FLAG, result.stdout)


if __name__ == "__main__":
    unittest.main()
