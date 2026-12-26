#!/usr/bin/env python3
"""Ratchet on `.unwrap()` and `.expect()` in the code voxel-core ships.

Usage:
    python3 unwrap_ratchet.py [--gdext] [--update | --list]

Use --gdext to check voxel-gdext/src against unwrap_gdext_baseline.json.

Counts the `.unwrap()` and `.expect(` calls that the library `voxel-core`
builds for its users, scope by scope, and compares them with
unwrap_baseline.json. A scope is a path under voxel-core/src: a top-level
module, which is a directory or a file lib.rs declares (`memory.rs`), or a
part of one that the baseline names apart. Left out of the count is what the
library is built without: whatever is under `#[cfg(test)]` or `#[test]`, and
the files such a module declares out of line (`#[cfg(test)] mod tests;`,
with the submodules of that file). Comments and string and char literals are
left out too. The integration tests, benches and examples of the crate are
outside `src/` and are not looked at.

    0  every scope has the count of its entry
    1  a scope is not at its entry. Above it: remove the calls, or raise the
       entry by hand, knowing what each added call is sure of. Below it: lower
       the entry, which --update does.
    2  the baseline and the tree disagree on what there is to count: a
       top-level module without an entry, an entry whose path is not under
       voxel-core/src any more, a baseline that cannot be read.

--update rewrites the baseline with what the tree has. It lowers an entry and
adds a missing module; it does not raise an entry, so a scope above its entry
is reported and the exit code stays 1. --list prints the count of every scope
and the total of the top-level modules. Standard library only, Python 3.10+.
"""
import argparse
import json
import re
import sys
from pathlib import Path, PurePosixPath

RUST = Path(__file__).resolve().parents[1]
SRC = RUST / "voxel-core" / "src"
BASELINE = Path(__file__).resolve().with_name("unwrap_baseline.json")
COMMENT = ("Calls of `.unwrap()` and `.expect()` in the code voxel-core ships, by scope: "
           "a path under voxel-core/src, a top-level module or a part of one. "
           "scripts/unwrap_ratchet.py, which scripts/tests runs, fails on a count above its "
           "entry and asks for a lower one on a count below it (--update lowers). "
           "format/vox, streams/region/region_file.rs and string/expression_parser.rs "
           "take what a file or a user gives and stay at zero.")

CALL = re.compile(r"\.\s*(unwrap|expect)\s*\(")
TOKEN = re.compile(r"[A-Za-z_][A-Za-z0-9_]*|[][(){};,#!<>]")
ATTRIBUTE = re.compile(r"\s*(#)\s*(!?)\s*\[")
CODE = re.compile(r"[^\"'/]+")
CHAR = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F_]{1,6}\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])'", re.S)
STRING = re.compile(r"\"(?:[^\"\\]|\\.)*\"", re.S)
BLOCK = re.compile(r"/\*|\*/")
NAME_CHARS = frozenset("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_")
ROOT_FILES = ("lib.rs", "main.rs", "mod.rs")
PREFIXES = ("pub", "async", "unsafe", "const", "extern")
TYPE_ITEMS = ("fn", "struct", "enum", "union", "impl", "trait")

ABOVE, BELOW, UNLISTED, GONE = "above", "below", "unlisted", "gone"


def _spaces(text):
    """`text` with every character that is not a newline made a space."""
    return re.sub(r"[^\n]", " ", text)


def _begins_name(text, i):
    """Whether the name char at `i` is the first of its name."""
    return i == 0 or text[i - 1] not in NAME_CHARS


def _string_start(text, quote):
    """Where the string literal whose opening quote is at `quote` begins:
    before its prefix (`b`, `c`, `r`, `br`, `cr` and the `#` of a raw string)
    where it has one, at the quote otherwise; whether it is raw; its `#`s."""
    start = quote
    while start > 0 and text[start - 1] == "#":
        start -= 1
    hashes = quote - start
    if start > 0 and text[start - 1] == "r" and _begins_name(text, start - 1):
        start -= 1
        if start > 0 and text[start - 1] in "bc" and _begins_name(text, start - 1):
            start -= 1
        return start, True, hashes
    if hashes == 0 and start > 0 and text[start - 1] in "bc" and _begins_name(text, start - 1):
        return start - 1, False, 0
    return quote, False, 0


def _string_end(text, quote):
    """Where the string literal opening at `quote` closes: at its quote, or,
    where it has none on its line, at the end of the line."""
    found = STRING.match(text, quote)
    if found is not None:
        return found.end()
    end = text.find("\n", quote)
    return len(text) if end < 0 else end


def _raw_end(text, quote, hashes):
    """Where the raw string literal opening at `quote` closes: after its
    quote and as many `#` as it opened with."""
    closing = '"' + "#" * hashes
    end = text.find(closing, quote + 1)
    return len(text) if end < 0 else end + len(closing)


def _comment_end(text, start):
    """Where the block comment opening at `start` closes, the nested ones
    counted."""
    depth = 1
    for found in BLOCK.finditer(text, start + 2):
        depth += 1 if found.group() == "/*" else -1
        if depth == 0:
            return found.end()
    return len(text)


def blank(text):
    """`text` with every comment and literal emptied, which keeps the place of
    what is left: a space where a comment or literal had any other character,
    its newline where either had one. A char literal is emptied as a string
    is, so that a bracket written in it is no bracket of the code. A lifetime
    and the label of a loop stay."""
    out = []
    size = len(text)
    i = 0
    while i < size:
        code = CODE.match(text, i)
        if code is not None:
            out.append(code.group())
            i = code.end()
            if i == size:
                break
        char = text[i]
        if char == "/" and text.startswith("//", i):
            end = text.find("\n", i)
            end = size if end < 0 else end
        elif char == "/" and text.startswith("/*", i):
            end = _comment_end(text, i)
        elif char == '"':
            start, raw, hashes = _string_start(text, i)
            end = _raw_end(text, i, hashes) if raw else _string_end(text, i)
            if start < i:
                # The prefix went out as code a moment ago: empty it too.
                out[-1] = out[-1][: start - i] + " " * (i - start)
            out.append(_spaces(text[i:end]))
            i = end
            continue
        elif char == "'":
            literal = CHAR.match(text, i)
            if literal is not None:
                # `b` of a byte literal, if there, went out as code already.
                out.append(_spaces(literal.group()))
                i = literal.end()
            else:
                out.append(char)  # a lifetime, the label of a loop
                i += 1
            continue
        else:
            out.append(char)
            i += 1
            continue
        out.append(_spaces(text[i:end]))
        i = end
    return "".join(out)


def _predicate(words, i):
    """A cfg predicate from `words[i]`: its name and the predicates it holds
    in its parentheses, and the index after it."""
    name = words[i]
    children = []
    i += 1
    if i < len(words) and words[i] == "(":
        i += 1
        while i < len(words) and words[i] != ")":
            if words[i] == ",":
                i += 1
            else:
                child, i = _predicate(words, i)
                children.append(child)
        i += 1
    return (name, children), i


def _test_only(predicate):
    """Whether a cfg predicate is on only in the test build. `any(test, ..)`
    is not: the library is also built with the other disjunct on."""
    name, children = predicate
    if name == "test":
        return True
    if name == "all":
        return any(_test_only(child) for child in children)
    if name == "any":
        return bool(children) and all(_test_only(child) for child in children)
    return False


def _test_only_attribute(words):
    """Whether an attribute, as the tokens between its brackets, is on only
    in the test build: `cfg(test)`, `cfg(all(test, ..))` or `test`."""
    if not words:
        return False
    predicate, _ = _predicate(words, 0)
    if predicate[0] == "cfg":
        return any(_test_only(child) for child in predicate[1])
    return _test_only(predicate)


def _attributes(code, found):
    """The outer attributes that follow one another from `found`: whether one
    of them makes what follows test-only, and where the last of them ends. An
    inner attribute (`#![...]`) stands alone: whether it is test-only, and
    where it ends."""
    test_only = False
    end = len(code)
    while found is not None:
        inner = bool(found.group(2))
        depth = 1
        words = []
        for token in TOKEN.finditer(code, found.end()):
            text = token.group()
            if text == "[":
                depth += 1
            elif text == "]":
                depth -= 1
                if depth == 0:
                    end = token.end()
                    break
            else:
                words.append(text)
        if inner:
            # An inner attribute stands for the item around it, not for the
            # first item of its body: it is not one of a group.
            return _test_only_attribute(words), True, end
        test_only = test_only or _test_only_attribute(words)
        found = ATTRIBUTE.match(code, end)
    return test_only, False, end


def _opens_generics(head):
    """Whether the tokens before a `;`, a `,` or a brace are the header of a
    function, a type or an implementation, where a `<` opens a generic
    argument. In a statement, a field or an arm a `<` compares."""
    i = 0
    while i < len(head) and head[i] in PREFIXES:
        i += 1
        if head[i - 1] == "pub" and i < len(head) and head[i] == "(":
            i = next((j for j in range(i, len(head)) if head[j] == ")"), len(head) - 1) + 1
    return i < len(head) and head[i] in TYPE_ITEMS


def _item_end(code, pos):
    """Where the thing that follows an attribute at `pos` ends: after the `;`
    or `,` that closes it where it stands, or after the block it opens, with
    the `else` that goes on with it; before a bracket that closes what
    stands around it. A `;` or `,` between the generic arguments of a header
    closes nothing. Gives too the name of a module it declares out of line."""
    depth = angles = 0
    block = False
    head = []
    generics = None
    while True:
        token = TOKEN.search(code, pos)
        if token is None:
            return len(code), None
        text = token.group()
        before = code[token.start() - 1:token.start()]
        pos = token.end()
        after = code[pos:pos + 1]
        if not block:
            head.append(text)
        if text == "<" and after not in "=<":
            angles += 1
        elif text == ">" and before not in "-=" and after != "=":
            angles = max(angles - 1, 0)
        if not block and depth == 0 and text in (";", ",", "{", "}", ")", "]"):
            if text in ("}", ")", "]"):  # closes what stands around it
                return token.start(), None
            if generics is None:
                generics = _opens_generics(head)
            if not (generics and angles):
                if text == "{":
                    block = True
                else:
                    if head[:2] == ["pub", "("] and ")" in head:
                        head = head[head.index(")") + 1:]
                    prefix = ["mod"] if head[:1] == ["mod"] else \
                        ["pub", "mod"] if head[:2] == ["pub", "mod"] else []
                    name = head[len(prefix):len(prefix) + 1]
                    if text == ";" and len(head) == len(prefix) + 2 and name[0].isidentifier():
                        return pos, name[0]
                    return pos, None
        if text in "([{":
            depth += 1
        elif text in ")]}":
            depth -= 1
            if block and depth == 0:
                following = TOKEN.search(code, pos)
                if following is None or following.group() != "else":
                    return pos, None
                block = False
                pos = following.end()


def test_regions(code):
    """What the test-only attributes of `code` (source with its comments and
    literals emptied) decorate: the spans to empty the same way, and the
    names of the modules they declare out of line."""
    spans = []
    modules = []
    pos = 0
    while True:
        found = ATTRIBUTE.search(code, pos)
        if found is None:
            return spans, modules
        start = found.start(1)
        test_only, inner, pos = _attributes(code, found)
        if inner and test_only:
            # An inner attribute covers the enclosing module only. The
            # matching closing brace is at depth zero relative to here.
            depth = 0
            for brace in re.finditer(r"[{}]", code[pos:]):
                if brace.group() == "{":
                    depth += 1
                elif depth:
                    depth -= 1
                else:
                    pos += brace.end()
                    break
            else:
                pos = len(code)
            spans.append((start, pos))
            continue
        if test_only:
            end, module = _item_end(code, pos)
            if module is not None:
                modules.append(module)
            spans.append((start, end))
            pos = end


def scan(text):
    """The `.unwrap()` and `.expect(` calls of one source file as the library
    has them: [(line, name)]. Gives too the names of the modules a test-only
    module of the file declares out of line."""
    code = blank(text)
    spans, modules = test_regions(code)
    calls = []
    line = 1
    last = 0
    hidden = iter(spans)
    stop = next(hidden, None)
    for found in CALL.finditer(code):
        while stop is not None and found.start() >= stop[1]:
            stop = next(hidden, None)
        if stop is not None and found.start() >= stop[0]:
            continue
        line += code.count("\n", last, found.start())
        last = found.start()
        calls.append((line, found.group(1)))
    return calls, modules


def _declared(src, file, module):
    """The paths under `src` that `mod module;` in the file `file` can be:
    its file, and the directory of that name where it has submodules."""
    near = PurePosixPath(file)
    folder = near.parent if near.name in ROOT_FILES else near.with_suffix("")
    near = (folder / module).as_posix()
    found = []
    if (src / f"{near}.rs").is_file():
        found.append(f"{near}.rs")
    if (src / near).is_dir():
        found.append(near)
    return found


def count_tree(src):
    """The calls of every source file under `src`, by path from there, and
    the paths a test-only module declares out of line, which are test code as
    a whole."""
    calls = {}
    declared = set()
    for path in sorted(src.rglob("*.rs")):
        file = path.relative_to(src).as_posix()
        calls[file], modules = scan(path.read_text(encoding="utf-8"))
        for module in modules:
            declared.update(_declared(src, file, module))
    return calls, declared


def library_calls(calls, declared):
    """The calls of the files the library is built with: not a file a
    test-only module declares, nor one under a directory such a module is."""
    def test_file(file):
        parts = file.split("/")
        return any("/".join(parts[:size]) in declared for size in range(1, len(parts) + 1))

    return {file: found for file, found in calls.items() if not test_file(file)}


def in_scope(calls, scope):
    """The calls under a scope: those of the file, or of every file under the
    directory."""
    return {file: found for file, found in calls.items()
            if file == scope or file.startswith(scope + "/")}


def count(calls, scope):
    """How many calls the scope has."""
    return sum(len(found) for found in in_scope(calls, scope).values())


def _calls(number):
    return f"{number} call" + ("" if number == 1 else "s")


def differences(src, calls, entries):
    """How the tree stands against the entries of the baseline ({scope:
    count}): one (kind, scope, now, was) for each scope that is not at its
    entry, for each top-level module without an entry and for each entry
    whose path is gone."""
    found = []
    for scope, was in entries.items():
        if not (src / scope).exists():
            found.append((GONE, scope, None, was))
            continue
        now = count(calls, scope)
        if now > was:
            found.append((ABOVE, scope, now, was))
        elif now < was:
            found.append((BELOW, scope, now, was))
    for module in sorted({file.split("/", 1)[0] for file in calls}):
        if module not in entries:
            found.append((UNLISTED, module, count(calls, module), None))
    return found


def report(problems, calls, name):
    """One line per problem, and under a scope that grew its files by count."""
    lines = []
    for kind, scope, now, was in problems:
        if kind == ABOVE:
            lines.append(f"{scope}: {_calls(now)} in the tree, {was} in {name}: "
                         "remove the calls, or raise the entry by hand")
            lines.extend(f"  {file}: {len(found)}"
                         for file, found in sorted(in_scope(calls, scope).items()) if found)
        elif kind == BELOW:
            lines.append(f"{scope}: {_calls(now)} in the tree, {was} in {name}: "
                         "lower the entry, which --update does")
        elif kind == UNLISTED:
            lines.append(f"{scope}: a top-level module with {_calls(now)} and no entry in {name}")
        else:
            lines.append(f"{scope}: an entry of {name} with nothing at that path "
                         "under voxel-core/src")
    return lines


def load(path):
    """The baseline at `path` as {scope: count}, and why it cannot be read
    where it cannot."""
    try:
        scopes = json.loads(path.read_text(encoding="utf-8"))["scopes"]
        if not isinstance(scopes, dict):
            raise TypeError("no \"scopes\" object")
        for scope, count in scopes.items():
            if not isinstance(scope, str) or isinstance(count, bool) \
                    or not isinstance(count, int) or count < 0:
                raise TypeError(f"the entry {scope!r} is not a scope with a count of calls")
        return dict(scopes), None
    except (OSError, UnicodeDecodeError, ValueError, TypeError, AttributeError) as exc:
        return None, f"{path.name}: unreadable baseline: {exc}"


def write(path, entries):
    """The baseline at `path` with these entries, by scope name."""
    document = {"comment": COMMENT if path == BASELINE else "Production unwrap and expect counts under voxel-gdext/src. Run scripts/unwrap_ratchet.py --gdext.", "scopes": dict(sorted(entries.items()))}
    path.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")


def main(argv=None):
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--update", action="store_true",
                        help="write the lower counts and the missing modules into the baseline")
    parser.add_argument("--list", action="store_true",
                        help="print the count of every scope and the total")
    parser.add_argument("--gdext", action="store_true", help="check the Godot library")
    args = parser.parse_args(argv)
    src = RUST / "voxel-gdext/src" if args.gdext else SRC
    baseline = BASELINE.with_name("unwrap_gdext_baseline.json") if args.gdext else BASELINE
    calls, declared = count_tree(src)
    calls = library_calls(calls, declared)
    entries, error = load(baseline)
    if entries is None:
        if not (args.update and not baseline.exists()):
            print(error, file=sys.stderr)
            return 2
        entries = {}
    problems = differences(src, calls, entries)
    if args.update:
        lowered = []
        for kind, scope, now, was in problems:
            if kind in (BELOW, UNLISTED):
                entries[scope] = now
                lowered.append(f"{scope}: {'-' if was is None else was} -> {now}")
        if lowered:
            write(baseline, entries)
            print("\n".join(lowered))
        problems = [problem for problem in problems if problem[0] in (ABOVE, GONE)]
    if args.list:
        scopes = sorted(set(entries) | {file.split("/", 1)[0] for file in calls})
        for scope in scopes:
            print(f"{scope:<36} {count(calls, scope):>6}")
        modules = [scope for scope in scopes if "/" not in scope]
        print(f"{'total':<36} {sum(count(calls, scope) for scope in modules):>6}")
    lines = report(problems, calls, baseline.name)
    if lines:
        print("\n".join(lines), file=sys.stderr if not args.list else sys.stdout)
    if any(kind in (GONE, UNLISTED) for kind, _, _, _ in problems):
        return 2
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
