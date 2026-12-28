#!/usr/bin/env python3
"""Which part of the system each file of mr-core and mr-parts belongs to, and every use that crosses
a line between two parts the wrong way.

  scripts/parting.py                 what crosses, by line: the files named and what of them
  scripts/parting.py 'L->B'          the same of one line, each use with the file it stands in
  scripts/parting.py --check         1 where more crosses a line than is recorded below, naming it
  scripts/parting.py --record        lowers what is recorded to what crosses now; it raises none
  scripts/parting.py --self-check    a planted wrong use is found, and an allowed one is none

The parts: D what defines a node, an edge type and an API; S the objects a pipeline's source describes
it with; L the library's nodes, edge types, APIs and the code they share; B the builder (compiler,
scheduler); P the pipelines, and the library's nodes as their sources place and wire them; T test code
(judges, test values, checks); H the host and the editor; W the worlds; X the roots of mr-parts, not
sorted yet. What a part may name: `ALLOWED`.

What crosses a line is counted by what is named, not by how many files name it: one more node using
what others use already changes no count. It sees paths written out, followed through re-exports to
the file defining the item; not methods called on values, nor what a macro writes. The binding tests
run `--check` and `--self-check`."""
import collections
import functools
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ALLOWED = {"D": "D", "S": "DS", "L": "DL", "B": "DSB", "P": "DSLBW", "W": "DLW", "T": "DSLBPTHWX", "H": "DSLBPTHWX"}

# How many things one part names of another it may not, per line; a line not here has none. They only fall.
RECORDED = {
    "B->H": 6,
    "L->B": 4,
    "L->H": 24,
    "L->X": 12,
    "W->X": 3,
}

CORE_D = {"model", "math", "choice", "backend", "wire"}
CORE_T = {"scoring", "sample", "fuzz", "known", "guard", "requested", "speed"}
CORE_H = {"renderer", "worker"}
SRC_T = {"probe", "same_bits"}
SRC_H = {"display", "feed", "flown", "host", "libraries", "motion", "paced", "paint", "sink", "view_number"}
SRC_B = {"boxed"}
# How a pipeline's source places the library's nodes and wires them.
SRC_P = {"parts", "placed"}
# What checks a node or an edge type, by its file's name: beside what it checks, or in `probes/`; and
# the procedures the types share, at the root of `nodes/`.
TEST_NAMES = {"tests.rs", "known.rs", "own_cases.rs", "fed.rs", "planted.rs", "checked.rs", "linked.rs", "shared_tests.rs"}


def part_of(rel):
    """The part of the file at `rel`, its path below crates/; `t`: a crate's own tests, which stay
    with their code and are not counted."""
    name, rel = rel.name, rel.parts
    if name.endswith("_tests.rs") or name == "tests.rs" or "tests" in rel[2:-1]:
        return "t"
    if rel[0] == "mr-core":
        top = rel[2].removesuffix(".rs")
        if top == "source" or top == "pipeline" and name not in ("chain.rs", "building.rs"):
            return "S"
        if top in CORE_D:
            return "D"
        return "T" if top in CORE_T else "H" if top in CORE_H else "B" if top != "lib" else "X"
    top = rel[1]
    if top in ("nodes", "edges", "apis", "worlds"):
        checks = name in TEST_NAMES or "probes" in rel[2:-1] or top == "nodes" and len(rel) == 3
        return "T" if checks else "W" if top == "worlds" else "L"
    if top == "pipelines":
        return "P"
    if top == "src":
        m = rel[2].removesuffix(".rs")
        return "T" if m in SRC_T else "H" if m in SRC_H else "B" if m in SRC_B else "P" if m in SRC_P else "X" if m == "lib" else "L"
    return "t"


def code(text):
    """`text` without comments, up to its test module."""
    text = re.sub(r"//[^\n]*", "", text)
    cut = re.search(r"#\[cfg\(test\)\]\s*(pub(\(crate\))?\s+)?mod \w+\s*\{", text)
    return text[:cut.start()] if cut else text


def expand(tree, prefix=()):
    """The paths a use tree names, each with the name it gives what it names."""
    tree = tree.strip()
    m = re.match(r"^((?:\w+\s*::\s*)*)\{(.*)\}$", tree, re.S)
    if m:
        pre = prefix + tuple(s.strip() for s in m.group(1).split("::") if s.strip())
        depth, part, out = 0, "", []
        for ch in m.group(2) + ",":
            if ch == "," and depth == 0:
                if part.strip():
                    out += expand(part, pre)
                part = ""
            else:
                depth += (ch == "{") - (ch == "}")
                part += ch
        return out
    tree, _, given = tree.partition(" as ")
    path = prefix + tuple(s.strip() for s in tree.split("::") if s.strip())
    if path[-1] == "self" and len(path) > 1:
        path = path[:-1]
    return [(path, given.strip() or path[-1])]


USE = r"use\s+([^;]+);"
VIS = r"pub(?:\([^)]*\))?\s+"
ITEM = re.compile(r"^(?:" + VIS + r")?(?:unsafe\s+)?(?:struct|enum|trait|fn|const|static|type|union)\s+(\w+)", re.M)


class Crate:
    """A crate's modules, each with its items and what it hands on, and its macros."""

    def __init__(self, src, read):
        self.mods, self.items, self.uses, self.macros = {}, {}, {}, {}
        for f in sorted(src.rglob("*.rs")):
            rel = f.relative_to(src).with_suffix("").parts
            mod = () if rel == ("lib",) else rel[:-1] if rel[-1] == "mod" else rel
            text = read(f)
            self.mods[mod] = f
            self.items[mod] = set(ITEM.findall(text))
            self.uses[mod] = [p for u in re.findall(r"^\s*" + VIS + USE, text, re.M) for p in expand(u)]
            for name in re.findall(r"macro_rules!\s+(\w+)", text):
                self.macros[name] = f

    def resolve(self, segs, mod, seen=None):
        """(file, item) the path `segs` names, walked from the module `mod`; None where it leaves the crate."""
        seen = set() if seen is None else seen
        if (segs, mod) in seen or not segs:
            return None
        seen.add((segs, mod))
        for i, seg in enumerate(segs):
            if seg == "crate" and i == 0:
                mod = ()
            elif seg == "self":
                continue
            elif seg == "super":
                mod = mod[:-1]
            elif mod + (seg,) in self.mods:
                mod = mod + (seg,)
            elif seg in self.items[mod]:
                return self.mods[mod], seg
            elif mod == () and seg in self.macros:
                return self.macros[seg], seg + "!"
            else:
                for path, name in self.uses[mod]:
                    if name in (seg, "*"):
                        path = path[:-1] + (seg,) if name == "*" else path
                        if got := self.resolve(path + segs[i + 1:], mod, seen):
                            return got
                return None
        return self.mods[mod], "(module)"


def paths_in(text):
    for u in re.findall(r"^\s*(?:" + VIS + r")?" + USE, text, re.M):
        yield from (p for p, _ in expand(u))
    for p in re.findall(r"(?<![\w:])(?:\$?crate|super|self|mr_core)(?:\s*::\s*\w+)+", text):
        yield tuple(s.strip().lstrip("$") for s in p.split("::"))


@functools.cache
def read(f):
    return code(f.read_text())


def crossings(planted=None):
    """Per line crossed the wrong way (`D->B`), what is named ((file, item)) with the files naming it.
    `planted`: code read as standing at the end of a file, by its path below crates/."""
    crates, planted = ROOT / "crates", planted or {}
    below = lambda f: f.relative_to(crates)
    text = lambda f: read(f) + planted.get(below(f).as_posix(), "")
    parts = crates / "mr-parts"
    core = Crate(crates / "mr-core/src", text)
    found = collections.defaultdict(lambda: collections.defaultdict(set))

    def note(f, to, name):
        a, b = part_of(below(f)), part_of(below(to))
        if b not in ALLOWED.get(a, b) and b != "t":
            found[f"{a}->{b}"][below(to).as_posix(), name].add(below(f).as_posix())

    for mod, f in core.mods.items():
        for p in paths_in(text(f)):
            if p[0] in ("crate", "super", "self") and (got := core.resolve(p, mod)):
                note(f, *got)
    shared = {f.stem: f for f in (parts / "src").glob("*.rs")}
    for f in sorted(parts.rglob("*.rs")):
        if f.relative_to(parts).parts[0] in ("tests", "build"):
            continue
        for p in paths_in(text(f)):
            if p[0] == "mr_core":
                if got := core.resolve(("crate",) + p[1:], ()):
                    note(f, *got)
            elif p[0] == "crate" and len(p) > 1:
                if p[1] in shared:
                    note(f, shared[p[1]], p[2] if len(p) > 2 else "(module)")
                elif p[1] not in ("nodes", "edges", "apis", "worlds", "pipelines"):
                    note(f, parts / "src/lib.rs", p[1])
    return found


def shown(line, named, whole=False):
    """What crosses `line`, by the file named; `whole`: each use with where it stands."""
    print(f"{line}: {len(named)} named, by {len(set().union(*named.values()))} files")
    by_file = collections.defaultdict(list)
    for (to, name), files in named.items():
        by_file[to].append((name, sorted(files)))
    for to, names in sorted(by_file.items()):
        print(f"  {to}: " + ", ".join(f"{name} {len(files)}" for name, files in sorted(names)))
        for name, files in sorted(names) if whole else []:
            print(*(f"    {name}: {f}" for f in files), sep="\n")


def grown(found):
    """The lines more crosses than is recorded."""
    return [line for line, named in sorted(found.items()) if len(named) > RECORDED.get(line, 0)]


def check():
    found = crossings()
    for line in (bad := grown(found)):
        print(f"parting: more crosses {line} than the {RECORDED.get(line, 0)} recorded: a part names what it may not"
              f" (which may name which: `scripts/parting.py`; each use: `scripts/parting.py '{line}'`)")
        shown(line, found[line])
    return 1 if bad else 0


def record():
    if bad := grown(found := crossings()):
        print(f"parting: more crosses {', '.join(bad)} than is recorded, and what is recorded only falls")
        return 1
    lines = "".join(f'    "{line}": {len(named)},\n' for line, named in sorted(found.items()))
    here = pathlib.Path(__file__)
    here.write_text(re.sub(r"(?m)^RECORDED = \{\n[^}]*\}", lambda _: f"RECORDED = {{\n{lines}}}", here.read_text(), count=1))
    return 0


def self_check():
    """A use of the builder planted in what defines a node, by a name the crate's root hands on, is found
    where it stands, and is more than is recorded; one of a definition planted there is nothing."""
    before, at = crossings(), "mr-core/src/model/port.rs"
    count = lambda found: {line: len(named) for line, named in found.items()}
    wrong = crossings({at: "\nfn planted(_: crate::CompiledPipeline) {}\n"})
    fine = crossings({at: "\nfn planted(_: crate::Library) {}\n"})
    new = {k: files for k, files in wrong["D->B"].items() if k not in before.get("D->B", {})}
    bad = []
    if new != {("mr-core/src/compile/mod.rs", "CompiledPipeline"): {at}}:
        bad.append(f"the planted use is found as {new}")
    if "D->B" not in grown(wrong):
        bad.append("the planted use is no more than is recorded")
    if {**count(before), "D->B": 0} != {**count(wrong), "D->B": 0}:
        bad.append("the planted use changes another line")
    if count(fine) != count(before):
        bad.append("an allowed use is counted")
    print(f"parting --self-check: {'ok' if not bad else 'FAILED'}", *bad, sep="\n  " if bad else "")
    return 1 if bad else 0


def main(args):
    if args in (["--check"], ["--record"], ["--self-check"]):
        return {"--check": check, "--record": record, "--self-check": self_check}[args[0]]()
    found = crossings()
    if args and (len(args) > 1 or args[0] not in found):
        print(f"nothing crosses {args[0]}" if re.fullmatch(r"\w->\w", args[0]) else __doc__)
        return 0 if re.fullmatch(r"\w->\w", args[0]) else 2
    for line in args or sorted(found):
        shown(line, found[line], whole=bool(args))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
