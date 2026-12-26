"""The ratchet on `.unwrap()` and `.expect()` in voxel-core: what it counts
of Rust source, how it judges a tree against the baseline, and that the tree
of the repository is at its baseline. The trees it judges are made up; the
repository is only read."""
from contextlib import redirect_stderr, redirect_stdout
import importlib.util
import io
import json
from pathlib import Path
import re
import tempfile
import unittest
from unittest.mock import patch

script = Path(__file__).resolve().parents[1] / "unwrap_ratchet.py"


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, script.with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ratchet = load_script("unwrap_ratchet")
HELD_AT_ZERO = ("format/vox", "streams/region/region_file.rs", "string/expression_parser.rs")

COUNTED = """\
fn work(option: Option<u8>, result: Result<u8, ()>) -> u8 {
    let first = option.unwrap();
    let second = result
        .expect("a call broken over two lines");
    let third = result.expect(
        "with its message on the next line",
    );
    first + second + third
}
"""

LEFT_OUT = r"""// .unwrap() in a line comment, with a quote " and /* and .expect(
/// .expect("in a doc comment")
//! .unwrap() in a module doc comment
/** .unwrap() /* .expect("nested") */ in a block doc comment */
/* .unwrap() /* .expect("nested") */ in a block comment */
let line = "x.unwrap() and \".expect(escaped)\"";
let url = "http://host/.unwrap()";
let glob = "a/*b.unwrap()*/c.expect(";
let raw = r#"d.unwrap() " .expect( " e"#;
let raw = r##"a.unwrap() "# b.expect( "##;
let bytes = b"..unwrap() \".expect(\")";
let raw_bytes = br#"x.unwrap()"#;
let text = c"..expect(\"";
fn chars() -> (char, char, char, char, char, char) {
    ('"', '\'', '{', '\\', 'u', '\u{1F600}')
}
fn lifetimes<'a>(text: &'a str) -> &'a str { text }
fn label() { 'outer: loop { break 'outer; } }
option.unwrap_or(0).unwrap_or_default().unwrap_or_else(|| 1);
option.unwrap_err().unwrap_unchecked();
widget.expected(1).expectation = 2;
"""

TEST_ONLY = """\
#![allow(dead_code)]
#[cfg(test)]
mod tests {
    fn a() { one.unwrap(); }
    mod inner { fn b() { two.expect("inner"); } }
    #[test]
    fn c() { three.unwrap(); }
}

#[cfg(test)]
mod more;

#[cfg(test)]
fn helper() -> Result<(), Error> {
    four?;
    five.unwrap();
    Ok(())
}

struct Hooks {
    live: u8,
    #[cfg(test)]
    probe: Option<Vec<(u8, u8)>>,
    #[cfg(test)] late: Option<u8>
}

#[cfg(test)]
#[allow(dead_code)]
struct Probe<T: Clone>(T)
where
    T: Send;

#[cfg(test)]
enum Kind {
    One,
    #[cfg(test)]
    Two(Option<u8>),
}

#[test]
fn a_test() {
    six.unwrap();
}

#[cfg(all(test, feature = "zstd"))]
fn zstd() { seven.unwrap(); }

#[cfg(test)]
use crate::testing::HOOK.map(|hook| hook.unwrap());

#[cfg(test)]
const PROBE: Option<u8> = None.filter(|value| *value > 1);

#[cfg(test)]
thread_local! {
    static COUNT: u8 = eight.unwrap();
}

fn body(option: Option<u8>) -> u8 {
    #[cfg(test)]
    if HOOK.with(|hook| hook.borrow().unwrap()) {
        return 0;
    } else if option.is_some() {
        return nine.unwrap();
    } else {
        return ten.unwrap();
    }
    #[cfg(test)]
    {
        eleven.unwrap();
    }
    #[cfg(test)]
    let _ = twelve.unwrap();
    #[cfg(test)]
    match option {
        Some(value) => value,
        None => thirteen.unwrap(),
    }
    #[cfg(test)]
    (fourteen.unwrap(), fifteen.expect("a tuple"));
    option.unwrap_or(0)
}

trait Runner {
    #[cfg(test)]
    fn probe(&self) -> Result<(), Error> {
        sixteen.unwrap()
    }
}

impl Hooks {
    #[cfg(test)]
    pub(crate) fn probe(&self, with: Option<u8>) -> u8 {
        seventeen.unwrap()
    }

    #[cfg(test)]
    fn generic(&self) -> Result<(), Error> {
        eighteen.unwrap()
    }

    #[cfg(test)]
    async unsafe fn guarded(&self) {}

    fn live(&self) -> u8 {
        nineteen.unwrap()
    }
}

fn last(option: Option<u8>) {
    #[cfg(test)]
    dbg!(option).unwrap()
}
"""

LIBRARY_TOO = """\
#![cfg(not(test))]
#[cfg(not(test))]
fn release() -> u8 { one.unwrap() }

#[cfg(any(test, feature = "zstd"))]
fn either() -> u8 { two.unwrap() }

#[cfg(feature = "zstd")]
fn zstd() -> u8 { three.unwrap() }

#[cfg(test)]
mod tests {
    fn a() { four.unwrap(); }
}
fn after() -> u8 { five.unwrap() }

#[cfg(all(test, feature = "zstd"))]
fn both() {}
fn following() -> u8 { six.expect("after a test-only fn") }

fn compared(option: Option<u8>, limit: u8) -> u8 {
    // Not attributed: counted like any other code, whatever it compares.
    if limit < 3 { option.unwrap() } else { 0 }
}

fn hooks(hooks: Hooks, #[cfg(test)] fail: bool, live: bool) -> u8 {
    let _ = (hooks, fail, live);
    seven.unwrap()
}

fn reserve(count: Option<u8>, #[cfg(test)] fail_after: bool) -> bool {
    #[cfg(test)]
    if fail_after {
        return false;
    }
    count.is_some()
}

fn after_reserve(option: Option<u8>) -> u8 {
    nine.unwrap()
}
"""

OUT_OF_LINE = {
    "lib.rs": "#[cfg(test)] mod tests;\nmod plain;\npub mod beta;\nfn a() { x.unwrap(); }\n",
    "tests.rs": "fn t() { y.unwrap(); z.expect(\"\"); }\n",
    "tests/helper.rs": "fn h() { w.unwrap(); }\n",
    "plain.rs": "#![cfg(test)]\nfn p() { p1.unwrap(); }\n",
    "beta/mod.rs": "#[cfg(test)]\nmod more;\nfn b() { b1.unwrap(); }\n",
    "beta/more/deep.rs": "fn d() { d1.unwrap(); }\n",
    "beta/live.rs": "fn l() { l1.unwrap(); l2.expect(\"\"); }\n",
}
# lib.rs 1, beta/mod.rs 1 and beta/live.rs 2; plain.rs is its own `#![cfg(test)]` and has none
TREE_CALLS = {"lib.rs": [(4, "unwrap")], "beta/mod.rs": [(3, "unwrap")],
              "beta/live.rs": [(1, "unwrap"), (1, "expect")], "plain.rs": []}
AT_BASELINE = {"lib.rs": 1, "beta": 3, "beta/live.rs": 2, "plain.rs": 0}
def row(scope, count):
    return f"{scope:<36} {count:>6}"


class Scan(unittest.TestCase):
    def calls(self, text):
        """The calls `text` has as the library is built with it, as
        [(line, name)], and the modules its test-only modules declare."""
        return ratchet.scan(text)

    def test_counts_the_calls_of_the_library_with_their_lines(self):
        self.assertEqual(self.calls(COUNTED)[0], [(2, "unwrap"), (4, "expect"), (5, "expect")])

    def test_nested_inner_attribute_and_multiline_literals(self):
        text = 'mod inner { #![cfg(test)] fn f(){ x.unwrap() } }\n'
        text += 'let s = "foo\n a.unwrap()\n bar"; b.expect("ok");\n'
        text += r"let c = '\x42'; c.unwrap();"
        self.assertEqual(self.calls(text)[0], [(4, "expect"), (5, "unwrap")])
        self.assertEqual(self.calls("#[cfg(test)] pub(crate) mod extras;")[1], ["extras"])
        self.assertNotIn("x42", ratchet.blank(text))

    def test_leaves_out_comments_and_strings(self):
        self.assertEqual(self.calls(LEFT_OUT)[0], [])
        # A char literal is emptied like a string: nothing of it is left.
        self.assertNotIn("1F600", ratchet.blank(LEFT_OUT))
        self.assertNotIn("'" + "{" + "'", ratchet.blank(LEFT_OUT))
        # What comes after them is code again.
        after = LEFT_OUT.count("\n") + 1
        self.assertEqual(self.calls(LEFT_OUT + "fn after() { later.unwrap() }\n")[0],
                         [(after, "unwrap")])

    def test_leaves_out_what_only_the_test_build_has(self):
        found, modules = self.calls(TEST_ONLY)
        lines = TEST_ONLY.splitlines()
        self.assertEqual([lines[line - 1].strip() for line, _ in found], ["nineteen.unwrap()"])
        self.assertEqual(modules, ["more"])

    def test_counts_what_the_library_is_built_with(self):
        found, _ = self.calls(LIBRARY_TOO)
        lines = LIBRARY_TOO.splitlines()
        self.assertEqual([lines[line - 1].strip() for line, _ in found], [
            "fn release() -> u8 { one.unwrap() }",
            "fn either() -> u8 { two.unwrap() }",
            "fn zstd() -> u8 { three.unwrap() }",
            "fn after() -> u8 { five.unwrap() }",
            "fn following() -> u8 { six.expect(\"after a test-only fn\") }",
            "if limit < 3 { option.unwrap() } else { 0 }",
            "seven.unwrap()",
            "nine.unwrap()",
        ])
        self.assertEqual([name for _, name in found].count("expect"), 1)

    def test_a_bracket_written_in_a_char_literal_is_no_bracket(self):
        """In what an attribute decorates, a char literal holds no bracket: an
        opening one does not carry the span past the item, so that the code
        after it is still counted, and a closing one does not end the span
        inside the literal, so that the test code after it is still left out."""
        literals = ("'('", "'['", "'{'", "')'", "']'", "'}'", "b'('", "b')'", "'\\u{28}'",
                    "'\\u{29}'", "'\\''", "'<'", "'>'", "','", "';'", "'#'", "'\"'")
        for literal in literals:
            with self.subTest(literal=literal):
                item = (
                    "const _: () = ();\n"
                    f"#[cfg(test)]\nfn probe() -> char {{ let bracket = {literal}; "
                    "hidden.unwrap(); bracket }}\n"
                    "#[test]\nfn too() -> char { also_hidden.expect(\"x\") }\n"
                    "fn live() -> u8 { one.unwrap() }\n"
                )
                self.assertEqual(self.calls(item)[0], [(6, "unwrap")])
                statement = (
                    "fn body(c: char) -> u8 {\n"
                    "    #[cfg(test)]\n"
                    f"    if c == {literal} {{\n"
                    "        hidden.unwrap();\n"
                    "    }\n"
                    "    live_one.unwrap();\n"
                    "    live_two.unwrap()\n"
                    "}\n"
                )
                self.assertEqual(self.calls(statement)[0], [(6, "unwrap"), (7, "unwrap")])

    def test_blank_keeps_the_place_of_what_is_left(self):
        text = COUNTED.replace("let first", "/* a\ncomment */ let // and one more\nfirst", 1)
        blanked = ratchet.blank(text)
        self.assertEqual(len(blanked), len(text))
        self.assertEqual(blanked.count("\n"), text.count("\n"))
        self.assertIn("option.unwrap();", blanked)
        self.assertNotIn("comment", blanked)
        self.assertEqual(self.calls(text)[0][0], (4, "unwrap"))


GROWN = ("calls in the tree, {} in unwrap_baseline.json: "
        "remove the calls, or raise the entry by hand")
LOWER = "call{} in the tree, {} in unwrap_baseline.json: lower the entry, which --update does"


class Tree(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.src = self.root / "src"
        self.baseline = self.root / "unwrap_baseline.json"

    def write(self, files, entries):
        for name, text in files.items():
            path = self.src / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        document = {"comment": "made up", "scopes": entries}
        self.baseline.write_text(json.dumps(document), encoding="utf-8")

    def run_ratchet(self, *arguments):
        """The exit code and the output of the script on the made-up tree."""
        out, err = io.StringIO(), io.StringIO()
        with patch.object(ratchet, "SRC", self.src), \
                patch.object(ratchet, "BASELINE", self.baseline), \
                redirect_stdout(out), redirect_stderr(err):
            code = ratchet.main(list(arguments))
        return code, out.getvalue(), err.getvalue()

    def test_the_files_a_test_only_module_declares_are_left_out(self):
        self.write(OUT_OF_LINE, {})
        calls, declared = ratchet.count_tree(self.src)
        self.assertEqual(sorted(declared), ["beta/more", "tests", "tests.rs"])
        self.assertEqual(ratchet.library_calls(calls, declared), TREE_CALLS)

    def test_a_tree_at_its_baseline_passes(self):
        self.write(OUT_OF_LINE, AT_BASELINE)
        self.assertEqual(self.run_ratchet(), (0, "", ""))

    def test_a_scope_above_its_entry_fails_and_names_its_files(self):
        files = dict(OUT_OF_LINE)
        files["beta/live.rs"] += "fn m() { m1.unwrap(); }\n"
        self.write(files, AT_BASELINE)
        code, out, err = self.run_ratchet()
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(err.splitlines(), [
            "beta: 4 " + GROWN.format(3),
            "  beta/live.rs: 3",
            "  beta/mod.rs: 1",
            "beta/live.rs: 3 " + GROWN.format(2),
            "  beta/live.rs: 3",
        ])

    def test_a_scope_below_its_entry_fails_until_the_entry_is_lowered(self):
        files = dict(OUT_OF_LINE, **{"beta/live.rs": "fn l() { l1.unwrap(); }\n"})
        self.write(files, AT_BASELINE)
        code, out, err = self.run_ratchet()
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(err.splitlines(), [
            "beta: 2 " + LOWER.format("s", 3),
            "beta/live.rs: 1 " + LOWER.format("", 2),
        ])

    def test_a_module_without_an_entry_and_an_entry_without_a_path_fail(self):
        files = dict(OUT_OF_LINE, **{
            "lib.rs": OUT_OF_LINE["lib.rs"] + "pub mod delta;\n",
            "delta.rs": "fn d() { d1.unwrap(); }\n",
        })
        self.write(files, {"lib.rs": 1, "beta": 3, "beta/gone.rs": 0, "plain.rs": 0})
        code, out, err = self.run_ratchet()
        self.assertEqual((code, out), (2, ""))
        self.assertEqual(err.splitlines(), [
            "beta/gone.rs: an entry of unwrap_baseline.json with nothing at that path under "
            "voxel-core/src",
            "delta.rs: a top-level module with 1 call and no entry in unwrap_baseline.json",
        ])

    def test_update_lowers_and_adds_but_never_raises(self):
        files = dict(OUT_OF_LINE, **{
            "beta/live.rs": "fn l() { l1.unwrap(); }\n"
                            "fn m() { m1.unwrap(); m2.unwrap(); m3.unwrap(); }\n",
            "lib.rs": "#[cfg(test)] mod tests;\nmod plain;\npub mod beta;\npub mod delta;\n",
            "delta.rs": "fn d() { d1.unwrap(); d2.unwrap(); }\n",
        })
        self.write(files, {"lib.rs": 1, "beta": 3, "beta/live.rs": 2})
        code, out, err = self.run_ratchet("--update")
        self.assertEqual(code, 1)
        self.assertEqual(out.splitlines(),
                         ["lib.rs: 1 -> 0", "delta.rs: - -> 2", "plain.rs: - -> 0"])
        self.assertEqual(err.splitlines(), [
            "beta: 5 " + GROWN.format(3),
            "  beta/live.rs: 4",
            "  beta/mod.rs: 1",
            "beta/live.rs: 4 " + GROWN.format(2),
            "  beta/live.rs: 4",
        ])
        entries, error = ratchet.load(self.baseline)
        self.assertIsNone(error)
        self.assertEqual(entries, {"lib.rs": 0, "beta": 3, "beta/live.rs": 2,
                                   "delta.rs": 2, "plain.rs": 0})
        # What the script wrote is what it documents the baseline as.
        document = json.loads(self.baseline.read_text(encoding="utf-8"))
        self.assertEqual(list(document["scopes"]), sorted(document["scopes"]))
        self.assertEqual(document["comment"], ratchet.COMMENT)

    def test_list_prints_every_scope_and_the_total(self):
        self.write(OUT_OF_LINE, AT_BASELINE)
        code, out, err = self.run_ratchet("--list")
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out.splitlines(), [
            row("beta", 3), row("beta/live.rs", 2), row("lib.rs", 1),
            row("plain.rs", 0), row("total", 4),
        ])

    def test_an_unreadable_baseline_fails(self):
        self.write(OUT_OF_LINE, {})
        self.baseline.write_text("{not json", encoding="utf-8")
        code, out, err = self.run_ratchet()
        self.assertEqual((code, out), (2, ""))
        self.assertIn("unreadable baseline", err)
        # An entry that is not a count of calls is not a baseline either.
        for scopes in ({"beta": "3"}, {"beta": -1}, {"beta": True}):
            with self.subTest(scopes=scopes):
                self.baseline.write_text(json.dumps({"scopes": scopes}), encoding="utf-8")
                code, _, err = self.run_ratchet()
                self.assertEqual(code, 2)
                self.assertIn("unreadable baseline", err)

    def test_update_leaves_an_entry_whose_path_is_gone(self):
        entries = dict(AT_BASELINE, **{"beta/gone.rs": 0})
        self.write(OUT_OF_LINE, entries)
        code, out, err = self.run_ratchet("--update")
        self.assertEqual((code, out), (2, ""))
        self.assertEqual(err.splitlines(), [
            "beta/gone.rs: an entry of unwrap_baseline.json with nothing at that path under "
            "voxel-core/src",
        ])
        self.assertEqual(ratchet.load(self.baseline), (entries, None))

    def test_update_makes_a_baseline_where_there_is_none(self):
        self.write(OUT_OF_LINE, {})
        self.baseline.unlink()
        code, out, _ = self.run_ratchet("--update")
        self.assertEqual((code, out.splitlines()),
                         (0, ["beta: - -> 3", "lib.rs: - -> 1", "plain.rs: - -> 0"]))
        entries, _ = ratchet.load(self.baseline)
        self.assertEqual(entries, {"lib.rs": 1, "beta": 3, "plain.rs": 0})
        code, _, err = self.run_ratchet()
        self.assertEqual(code, 0, err)


class Repository(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        calls, declared = ratchet.count_tree(ratchet.SRC)
        cls.calls = ratchet.library_calls(calls, declared)
        cls.entries, cls.error = ratchet.load(ratchet.BASELINE)

    def modules(self):
        """The top-level modules lib.rs declares, as the paths they are under
        voxel-core/src."""
        lib = (ratchet.SRC / "lib.rs").read_text(encoding="utf-8")
        modules = [name if (ratchet.SRC / name).is_dir() else f"{name}.rs"
                   for name in re.findall(r"^pub mod (\w+);", lib, re.M)]
        return sorted(modules + ["lib.rs"])

    def test_godot_library_is_at_its_baseline(self):
        self.assertEqual(ratchet.main(["--gdext"]), 0)

    def test_the_tree_is_at_its_baseline(self):
        self.assertIsNone(self.error, self.error)
        problems = ratchet.differences(ratchet.SRC, self.calls, self.entries)
        self.assertEqual(problems, [],
                         "\n".join(ratchet.report(problems, self.calls, ratchet.BASELINE.name)))

    def test_every_top_level_module_has_its_entry(self):
        modules = set(self.modules())
        self.assertEqual(sorted(modules - set(self.entries)), [])
        self.assertEqual(sorted(scope for scope in self.entries
                                if scope.split("/")[0] not in modules), [])

    def test_what_takes_a_file_or_a_users_text_stays_at_zero(self):
        for scope in HELD_AT_ZERO:
            with self.subTest(scope=scope):
                self.assertEqual(self.entries.get(scope), 0)
                self.assertEqual(ratchet.count(self.calls, scope), 0)


if __name__ == "__main__":
    unittest.main()
