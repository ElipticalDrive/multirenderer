#!/usr/bin/env python3
"""The repository's layout (docs/development.md, Layout), held over the tree's files.

  scripts/layout.py                 check; prints errors, warnings and one line of totals; exit 1
                                    on an error
  scripts/layout.py --self-check    the check over planted trees, and over the nodes laid out wrong
                                    that the build's own test refuses

Errors: a page of docs/ over WORDS words; a directory of the first two levels without its line
in the Layout. Warnings: a source file over LINES lines; a directory of more than ENTRIES
entries whose line does not say it is `flat`. A line is "- `PATH/`: what it holds", with
`(flat)` before the colon where the directory's entries are found by name through a tool, or
`(vendored)` where what lies under it is another's: it is held to no size.

Errors too, without building, in the build's words: what is wrong in a node type's directory
(`nodes/TYPE/`, of the library and of a program's own beside its source) with a node's, a
reference's or a procedure's JSON, its keys, where it lies and what it points at. The places, the
keys and the words are `crates/mr-parts/build/layout.json`'s, which `build/nodes.rs` reads too."""
import json
import pathlib
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
PAGE = "docs/development.md"
WORDS, LINES, ENTRIES = 2500, 2000, 50
SOURCE = (".rs", ".py", ".wgsl")
PARTS = "crates/mr-parts"
LAID = json.loads((ROOT / PARTS / "build/layout.json").read_text())
LINE = re.compile(r"- `([^`]+)/`(?: \((flat|vendored)\))?: \S")


def described(page):
    """Directory -> what its line of the page's Layout says of it ("", "flat" or "vendored")."""
    section = re.search(r"^## Layout\n(.*?)(?=^## |\Z)", page, re.M | re.S)
    lines = section.group(1).splitlines() if section else []
    return {m.group(1): m.group(2) or "" for l in lines if (m := LINE.match(l))}


def check(root, files):
    """(errors, warnings) of the tree at `root` holding `files`, paths relative to it."""
    errors, warnings, held = [], [], {}
    for f in files:
        parts = f.split("/")
        for depth in range(1, len(parts)):
            held.setdefault("/".join(parts[:depth]), set()).add(parts[depth])
    lines = described((root / PAGE).read_text())
    others = tuple(f"{d}/" for d, says in lines.items() if says == "vendored")
    errors += [f"{d}/: no line in {PAGE} (Layout)"
               for d in sorted(held) if d.count("/") < 2 and d not in lines]
    warnings += [f"{d}/: {len(held[d])} entries, more than {ENTRIES}: divide it by subject"
                 for d in sorted(held)
                 if len(held[d]) > ENTRIES and lines.get(d) != "flat" and not f"{d}/".startswith(others)]
    for f in files:
        if f.startswith("docs/") and f.endswith(".md"):
            if (n := len((root / f).read_text().split())) > WORDS:
                errors.append(f"{f}: {n} words, more than {WORDS}")
        elif f.endswith(SOURCE) and not f.startswith(others):
            if (n := len((root / f).read_bytes().splitlines())) > LINES:
                warnings.append(f"{f}: {n} lines, more than {LINES}: divide it by subject")
    return errors, warnings


def said(error, /, **names):
    """The words of the error `error`, each `{NAME}` put in."""
    words = LAID["says"][error]
    for name, value in names.items():
        words = words.replace("{%s}" % name, value)
    return words


def fits(v, kind):
    """Whether `v` is of the kind `kind`, of those that are no thing with keys of its own."""
    whole = lambda v: type(v) is int and 0 <= v < 1 << 64
    by_name = lambda of: isinstance(v, dict) and bool(v) and all(map(of, v.values()))
    text = lambda v: isinstance(v, str) and bool(v)
    return {"a text": text, "a path": text, "a shared module": text, "a path or null": lambda v: v is None or text(v),
            "a whole number": whole, "a number": lambda v: type(v) in (int, float),
            "true": lambda v: v is True, "texts by name": lambda _: by_name(text),
            "whole numbers by device": lambda _: by_name(whole)}[kind](v)


def keys(says, of):
    """(what is wrong with the keys of `says`, a thing of the kind `of`; the (key, path) of what in
    it leads somewhere)."""
    wrong, led = [], []
    known = [k.split(": ") for k in LAID["keys"][of]]
    names = [k.rstrip("?") for k, _ in known]
    every = ", ".join(names)
    wrong += [said("unknown", key=k, of=of, all=every) for k in sorted(set(says) - set(names))]
    for (stated, kind), key in zip(known, names):
        if key not in says:
            if not stated.endswith("?"):
                wrong.append(said("unsaid" if kind.endswith("or null") else "missing", key=key, of=of))
            continue
        v, inner = says[key], kind.removeprefix("a list of ")
        if kind == "one of":
            if v not in LAID["one of"][key]:
                wrong.append(said("one of", key=key, all=", ".join(LAID["one of"][key])))
        elif inner in LAID["keys"]:
            each = [v] if inner == kind else v
            if isinstance(each, list) and all(isinstance(o, dict) for o in each):
                for o in each:
                    more = keys(o, inner)
                    wrong += more[0]
                    led += more[1]
            else:
                wrong.append(said("kind", key=key, kind=kind))
        elif not fits(v, kind):
            wrong.append(said("kind", key=key, kind=kind))
        elif kind == "whole numbers by device":
            devices = LAID["one of"]["device"]
            wrong += [said("device", key=key, name=d, all=", ".join(devices))
                      for d in v if d not in devices]
        elif key in LAID["leads to"] and v is not None:
            led.append((key, v))
    either = LAID["either"].get(of)
    if either and sum(k in says for k in either) != 1:
        wrong.append(said("either", of=of, all=", ".join(either)))
    wrong += [said("together", key=k, other=other) for k, other in LAID["together"].get(of, [])
              if k in says and other not in says]
    return wrong, led


def laid(root, files, library=None):
    """(the JSONs found, each a dict; the errors) of the nodes laid out in the directory `root`, whose
    files are `files`, paths relative to it; `library`: that of the library, (its JSONs, its files),
    where `root` is a program's."""
    held, beside = set(files), library or ([], set())
    found, wrong = [], []
    apis = sorted(f.split("/")[1] for f in files if re.fullmatch(r"apis/[^/]+/mod\.rs", f))
    apis += sorted(f.split("/")[1] for f in beside[1] if re.fullmatch(r"apis/[^/]+/mod\.rs", f))
    modules = {f[:-3] for f in held | set(beside[1]) if re.fullmatch(r"nodes/[^/]+/shared/[^/]+\.rs", f)}
    by_type = {}
    for f in files:
        parts = f.split("/")
        if parts[0] == "nodes" and len(parts) > 2:
            by_type.setdefault(parts[1], []).append(f)
    declares = lambda ty, held: f"nodes/{ty}/contract.rs" in held

    def add(ty, place, kind, path):
        at = path.removesuffix(".json")
        name = posixpath.basename(at)
        put = lambda error, **names: wrong.append(f"{path}: {said(error, **names)}")
        if kind is None:
            places = sorted(p.removeprefix("nodes/T/") for p in LAID["places"] if p.startswith("nodes/T/"))
            return put("place", place=place, all=", ".join(places))
        # One written for one API alone (`STEM-API`); a procedure tests nodes, whatever they are for.
        stem, api = name.split("-", 1) if "-" in name and kind != "a procedure" else (name, None)
        if not re.fullmatch("[a-z][a-z0-9_]*", stem):
            put("name")
        if api is not None and api not in apis:
            put("api", api=api, all=", ".join(apis) or "none")
        code = {f"{at}.rs", f"{at}/mod.rs"} & held
        if not code:
            put("code", name=name)
        try:
            says = json.loads((root / path).read_text())
        except ValueError:
            says = None
        if not isinstance(says, dict):
            put("json")
        elif code:
            found.append(dict(ty=ty, place=place, kind=kind, name=name.replace("-", "_"), at=at, says=says,
                              stem=None if api is None else stem))

    for ty, own in sorted(by_type.items()):
        here = f"nodes/{ty}/"
        jsons = [f for f in own if f.endswith(".json") and f.count("/") == 2]
        dirs = sorted({f.split("/")[2] for f in own if f.count("/") > 2})
        jsons = sorted(jsons) + [f for d in dirs if f"{here}{d}.json" not in jsons
                                 for f in sorted(own) if f.endswith(".json") and posixpath.dirname(f) == here + d]
        if jsons and not declares(ty, held) and not declares(ty, beside[1]):
            wrong.append(f"nodes/{ty}: {said('undeclared', type=ty)}")
        for f in jsons:
            place = "/".join(f.split("/")[2:-1])
            add(ty, place, LAID["places"].get(f"nodes/T/{place}" if place else "nodes/T"), f)
        # The unit tests of a module of the type are that module's own, which names them.
        nodes = {posixpath.basename(f)[:-5].replace("-", "_"): f[:-5] for f in reversed(jsons) if "/tests/" not in f}
        for f in sorted(own):
            if not (m := re.fullmatch(rf"{here}tests/([^/]+)\.rs", f)) or f"{f[:-3]}.json" in held:
                continue
            at = nodes.get(m[1], here + m[1])
            shared = f"{here}shared/{m[1]}.rs"
            code = next((c for c in (f"{at}.rs", f"{at}/mod.rs", shared) if c in held), None)
            if code and f'tests/{m[1]}.rs"]' not in (root / code).read_text():
                wrong.append(f"{f}: {said('unrun', name=m[1])}")
    for f in sorted(f for f in files if re.fullmatch(r"nodes/[^/]+\.json", f)):
        add("", "", LAID["places"]["nodes"], f)

    every = found + beside[0]
    for k, f in enumerate(found):
        put = lambda text: wrong.append(f"{f['at']}.json: {text}")
        before = [o for o in found[:k] if "a procedure" not in (o["kind"], f["kind"])]
        # A stem is known as a node is: no node has its name.
        if same := [o for o in before if o["name"] in (f["name"], f["stem"]) or o["stem"] == f["name"]]:
            put(said("twice", other=f"{same[0]['at']}.json"))
        if f["stem"] and (o := next((o for o in before if o["stem"] == f["stem"]), None)):
            layout = lambda f: json.dumps(f["says"]["layout"], ensure_ascii=False) if "layout" in f["says"] else "none"
            if (o["ty"], o["place"]) != (f["ty"], f["place"]):
                put(said("stem", other=f"{o['at']}.json"))
            elif layout(o) != layout(f):
                put(said("layouts", layout=layout(f), other=f"{o['at']}.json", others=layout(o)))
        why, led = keys(f["says"], f["kind"])
        for w in why:
            put(w)
        if isinstance(path := f["says"].get("layout"), str) and path:
            at = lambda path: posixpath.normpath(posixpath.join(posixpath.dirname(f["at"]), path))
            there = sorted(m for m in modules if m.startswith(f"nodes/{f['ty']}/"))
            if at(path) not in there:
                up = "../" if f["place"] else ""
                put(said("module", key="layout", path=path,
                         all=", ".join(f"{up}shared/{posixpath.basename(m)}" for m in there) or "none"))
        for key, path in led:
            what = LAID["leads to"][key]
            to = posixpath.normpath(posixpath.join(posixpath.dirname(f["at"]), path))
            up = "../" if f["place"] else ""
            of = sorted(f"{up}{o['place']}/{posixpath.basename(o['at'])}" for o in every
                        if f["ty"] and o["ty"] == f["ty"] and o["kind"] == f"a {what}")
            names = dict(key=key, path=path, what=what, all=", ".join(of) or "none")
            there = next((o for o in every if o["at"] == to), None)
            if there is None:
                put(said("nothing", **names))
            elif there["ty"] == "":
                put(said("shared", key=key, path=path, type=f["ty"]))
            elif there["ty"] != f["ty"]:
                put(said("type", key=key, path=path, type=there["ty"]))
            elif there["kind"] != f"a {what}":
                put(said("what", **names))
    return found, wrong


def nodes(root=ROOT / PARTS):
    """The nodes laid out in the directory `root`, the library's where none is said, by their names: each
    (its node type, what it is, its path from `root` without the ending; its JSON says the rest)."""
    files = [p.relative_to(root).as_posix() for p in (root / "nodes").rglob("*") if p.is_file()]
    return {f["name"]: (f["ty"], f["kind"].removeprefix("a "), f["at"])
            for f in laid(root, files)[0] if f["kind"] != "a procedure"}


def procedure(ty, root=ROOT / PARTS):
    """The path in the directory of the node type `ty` of its first test procedure; None where it has none."""
    found = sorted((root / "nodes" / ty / "tests").glob("*.json"))
    return f"tests/{found[0].stem}" if found else None


def linked(ty, root=ROOT / PARTS):
    """The files testing the node type `ty` alone: those of its `tests/` that are no procedure and no module's
    own unit tests."""
    named = {m for f in (root / "nodes" / ty).rglob("*.rs") for m in re.findall(r'^#\[path = "(?:\.\./)*tests/(\w+)\.rs"\]', f.read_text(), re.M)}
    return [f for f in sorted((root / "nodes" / ty / "tests").glob("*.rs")) if not f.with_suffix(".json").is_file() and f.stem not in named]


def code(at, root=ROOT / PARTS):
    """The file holding the code of the node at `at` (`nodes`): the one beside its JSON, or its directory's `mod.rs`."""
    one = root / f"{at}.rs"
    return one if one.is_file() else root / at / "mod.rs"


def check_laid(root, files):
    """The errors of every directory of the tree holding nodes laid out so: the library's (named as
    the build names them), then a program's or the fixtures', laid over it."""
    of = lambda d: [f.removeprefix(f"{d}/") for f in files if f.startswith(f"{d}/")]
    library = of(PARTS)
    found, errors = laid(root / PARTS, library)
    others = {m.group(1) for f in files if (m := re.match(r"(.+?)/nodes/[^/]+/(?:[^/]+/)?[^/]+\.json$", f))}
    for d in sorted(others - {PARTS}):
        errors += [f"{d}/{e}" for e in laid(root / d, of(d), (found, set(library)))[1]]
    return errors


def tree():
    """The tree's files: tracked, or new and not ignored."""
    out = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
                         cwd=ROOT, capture_output=True, text=True, check=True).stdout
    return sorted(f for f in set(out.split("\0")) if f and (ROOT / f).is_file())


def self_check():
    """Each planted tree against what it must give; 0 when each does."""
    words = lambda n: "word " * n
    layout = lambda *lines: "# R\n\n## Layout\n\n" + "".join(f"{l}\n" for l in lines) + "\n## Other\n"
    base = layout("- `docs/`: the pages.", "- `a/`: a.")
    many = lambda d, n: {f"{d}/f{i}.txt": "" for i in range(n)}
    # (name, files beside the page, the page, errors, warnings): each error and warning by the
    # words it must hold.
    cases = [
        ("at the limits", {"docs/p.md": words(WORDS), "a/s.rs": "\n" * LINES, **many("a/b", ENTRIES)},
         layout("- `docs/`: d.", "- `a/`: a.", "- `a/b/`: b."), [], []),
        ("a page too long", {"docs/x/p.md": words(WORDS + 1)},
         layout("- `docs/`: d.", "- `docs/x/`: x."), [("docs/x/p.md", "words")], []),
        ("prose outside docs/", {"a/p.md": words(WORDS + 1)}, base, [], []),
        ("a source too long", {"a/s.rs": "\n" * (LINES + 1)}, base, [], [("a/s.rs", "lines")]),
        ("a directory without its line", {"a/b/c/s.txt": ""}, base, [("a/b/", "no line")], []),
        ("a line outside the Layout", {"z/s.txt": ""}, base + "- `z/`: z.\n", [("z/", "no line")], []),
        ("a third level needs none", {"a/b/c/s.txt": ""},
         layout("- `docs/`: d.", "- `a/`: a.", "- `a/b/`: b."), [], []),
        ("browsed past its entries", many("a/b/c", ENTRIES + 1),
         layout("- `docs/`: d.", "- `a/`: a.", "- `a/b/`: b."), [], [("a/b/c/", "entries")]),
        ("flat past its entries", {**many("a", ENTRIES + 1), "a/s.rs": "\n" * (LINES + 1)},
         layout("- `docs/`: d.", "- `a/` (flat): a."), [], [("a/s.rs", "lines")]),
        ("vendored", {**many("a/b", ENTRIES + 1), "a/b/s.rs": "\n" * (LINES + 1)},
         layout("- `docs/`: d.", "- `a/` (vendored): a.", "- `a/b/`: b."), [], []),
    ]
    bad = []
    for name, files, page, errors, warnings in cases:
        files = {**files, PAGE: page}
        with tempfile.TemporaryDirectory() as root:
            for f, text in files.items():
                (path := pathlib.Path(root) / f).parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text)
            got = check(pathlib.Path(root), sorted(files))
        for kind, want, said in zip(("errors", "warnings"), (errors, warnings), got):
            if len(want) != len(said) or not all(all(w in s for w in ws) for ws, s in zip(want, said)):
                bad.append(f"{name}: {kind} {said}, not those of {want}")
    # The nodes laid out in the fixtures, right as they stand and wrong as each case has them.
    fixtures = ROOT / PARTS / "tests/fixtures"
    refused = json.loads((fixtures / "refused.json").read_text())
    for case in [{"case": "the fixtures", "with": {}, "says": []}, *refused]:
        with tempfile.TemporaryDirectory() as root:
            root = pathlib.Path(root)
            shutil.copytree(fixtures / "nodes", root / "nodes")
            for f, text in case["with"].items():
                if text is None:
                    (root / f).unlink()
                else:
                    (root / f).parent.mkdir(parents=True, exist_ok=True)
                    (root / f).write_text(text)
            files = sorted(p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file())
            got = laid(root, files)[1]
        if got != case["says"]:
            bad.append(f"{case['case']}: {got}, not {case['says']}")
    print(f"layout --self-check: {'ok' if not bad else 'FAILED'} ({len(cases) + len(refused) + 1} cases)")
    for b in bad:
        print(f"  {b}")
    return 1 if bad else 0


def main():
    if sys.argv[1:] == ["--self-check"]:
        return self_check()
    if sys.argv[1:]:
        print(__doc__)
        return 2
    files = tree()
    errors, warnings = check(ROOT, files)
    errors += check_laid(ROOT, files)
    for p in errors:
        print(p)
    for p in warnings:
        print(f"warning: {p}")
    print(f"layout: {len(files)} files, {len(errors)} error(s), {len(warnings)} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
