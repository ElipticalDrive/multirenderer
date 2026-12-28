"""The gate a change needs, chosen from the paths it touches (`scripts/check.py changed`).

A node's own paths lie in its node type's directory, `crates/mr-parts/nodes/TYPE/` or `references/`, `generators/`
or `probes/` there: its code, `NAME.rs` or `NAME/`, the JSON beside it, `NAME.json` (its registration:
build.rs finds every such file), its unit tests, `TYPE/tests/NAME.rs`, and its score records
`records/*/NAME.txt` (a record file holds its node's keys alone). A change whose every path
is some nodes' own is gated by `node NAME` for each of them, when each is
self-contained: its JSON exists, and no file outside its own paths says its name as a word
(a program, test, script or other part naming it depends on it, so a change to it can break what
`node NAME` does not run; documentation, `docs/` and markdown, runs nothing and is not
read). Anything else takes the fallback, with `nodes` (every node by its test, and so every score) and
`references` (what those checks themselves are) where a path lies under
`SCORED`, code every score hangs on (but not where all that does is a new node instance or edge type, which
no score there was before can hang on: `reached`), and the test files that hold the contract of the kind of part it
lies in (`KEPT`; contract.py `holding` reads them from the kind's table), `graphs` for a graph kept as
source. Beside the fallback too, `node N` runs for each
node touched or added (a path of its own changed, its JSON there; where every path
is nodes' own, a record alone counts), so it checks no less than the shortcut would; and
where every path is nodes' own but some are named elsewhere, the test files that name
them (found by the same search) are run.
A node so gated that has no record (`unrecorded`) fails the gate: nothing would be there to
compare with next time.
The nodes a changed one judges, whose recorded scores (`records/node-scores/N.txt`) hold a
key ` vs NAME (`, hang on it by those scores alone: whatever the gate, each not gated itself is
scored against its record, all in one run, unless `nodes` is run, which scores every one
(as it is where a judged one is no node there any more). The work is a node's own checks, the scores of what it judges and the tests naming
it."""
import re
import subprocess

NODES = "crates/mr-parts/nodes/"
# What of a node type's directory is no node's own: its declaration and its tests (`UNITS`); what its nodes
# share has no JSON beside it, and so no node of its name (`exists`).
OWN = re.compile(rf"^{re.escape(NODES)}[a-z][a-z0-9_]*/(?!contract\.rs$|tests/)(?:(?:references|generators|probes)/)?"
                 r"([a-z][a-z0-9_]*)(?:/|\.rs$|\.json$)|^records/[^/]+/([a-z][a-z0-9_]*)\.txt$")
# A file of a node type's `tests/`: a node's unit tests where it has the node's name, else a procedure, the unit
# tests of what its nodes share, or a test of the type, linked with the library (tests/linked.rs).
UNITS = re.compile(rf"^{re.escape(NODES)}[a-z][a-z0-9_]*/tests/([a-z][a-z0-9_]*)\.rs$")
FALLBACK = ["clippy", "test", "units", "binding"]
# The scheduler, compiler and checker, what tests share, and what nodes' code is made of.
SCORED = ("crates/mr-core/", "crates/mr-testing/",
          *(f"crates/mr-parts/{d}/" for d in ("src", "edges", "nodes", "apis", "build")))
# Where the library's other kinds of thing lie, whose contracts have tables; `src`: what they share.
KEPT = re.compile(r"^crates/mr-parts/(nodes|edges|apis|worlds|pipelines|src)/")
# A node type's directory, what lies in it no node's own (`owner`), or an edge type's.
TYPE = re.compile(r"^crates/mr-parts/(nodes|edges)/([a-z][a-z0-9_]*)/")
TEST_FILE = re.compile(r"^(?:crates/[^/]+/)?tests/([^/]+)\.rs$")


def owner(path, exists=lambda name: False):
    """The node whose own path `path` is, or None; unit tests are the node's whose name they have, if it is one
    (`exists`)."""
    m = OWN.match(path)
    return m and (m[1] or m[2]) or ((u := UNITS.match(path)) and exists(u[1]) and u[1] or None)


def choose(paths, exists, named_by, judged_by, fallback=FALLBACK, there=lambda path: True,
           holding=lambda where, new=False: (), types=(), reach=None):
    """(kind, check.py arguments, nodes to gate, nodes to score, reason) for the changed
    `paths`: kind `node` (no arguments), `fallback` (its arguments `fallback` and the test
    files the change asks for), or `none`. To score: those a changed one judges, neither gated
    nor scored by the arguments. `exists(name)`: its JSON is there; `named_by(name)`: the files
    outside its own paths saying its name (empty if none); `judged_by(name)`: the nodes whose
    recorded scores are against it; `there(path)`: the file is there (a test file removed is not
    asked for); `holding(where)`: the test files holding the contract of what lies there (`KEPT`), and
    `holding(where, True)`: what a new type there is held to where new parts alone reach it;
    `types`: the directories (`nodes/NAME`) of the node instance and edge types the change adds; `reach`: why a
    part there was before may reach one of them, None where none does (`reached`)."""
    if not paths:
        return "none", [], [], [], "nothing changed"
    own = lambda p: owner(p, exists)
    names = sorted({own(p) for p in paths if own(p)})
    outside = [p for p in paths if not own(p)]
    # What a changed node judges: a record alone changed changes no judge.
    touches = {own(p) for p in paths if p.startswith(NODES)}
    judged = {j for n in names if n in touches for j in judged_by(n)}
    # One that is no node any more has no `node NAME`.
    apart = sorted(j for j in judged if not exists(j))
    why, naming = None, set()
    if outside:
        why = f"{outside[0]} lies in no node" + (f" ({len(outside) - 1} more)" if len(outside) > 1 else "")
    else:
        for n in names:
            if not exists(n):
                why = f"node {n} has no JSON (removed or not a node)"
                break
            if by := named_by(n):
                naming |= {m[1] for f in by if (m := TEST_FILE.match(f))} | {"linked" for f in by if UNITS.match(f) and not own(f)}
                why = why or f"node {n} is named outside its own paths, by {by[0]}"
        if apart and why is None:
            why = f"{', '.join(names)} judging {', '.join(apart)}, no node of the library"
        if why is None:
            return "node", [], names, sorted(judged - set(names)), f"every path is own to {', '.join(names)}, named nowhere else"
    # A type of its own: nothing scored before hangs on it, and what is new is gated by itself.
    # What of a node is its own hangs nothing else on it.
    alone = lambda p: own(p) or p.endswith(".md") or reach is None and (m := TYPE.match(p)) and f"{m[1]}/{m[2]}" in types
    if types:
        why += f"; new {', '.join(types)}: " + (f"every score, as {reach}" if reach else "reached by new parts alone")
    # A record alone beside other paths touches no node (re-recording is no change to one).
    gated = [n for n in names if exists(n)
             and (not outside or n in touches)]
    touched = sorted({m[1] for p in paths if (m := TEST_FILE.match(p)) and there(p)} | naming
                     | {"linked" for p in outside if UNITS.match(p)}
                     | {t for p in paths if not own(p) and not p.endswith(".md") and (m := KEPT.match(p)) for t in (holding(m[1], True) if alone(p) else holding(m[1]))}
                     # One removed: what is left of it (its record) breaks the tables' promises.
                     | {t for n in names if not exists(n) for t in holding("src")}
                     | ({"graphs"} if any(p.startswith("graphs/") for p in paths) else set())
                     | ({"nodes", "references"} if apart or any(p.startswith(SCORED) and not alone(p) for p in paths) else set()))
    # A test named alone runs with its file where that is asked for.
    touched = [t for t in touched if "::" not in t or t.split("::")[0] not in (*touched, *fallback)]
    more = [t for t in touched if t not in FALLBACK and t not in fallback] if "test" in fallback else []
    args = [*fallback, *more]
    every = "test" in args and "nodes" in args
    return "fallback", args, gated, [] if every else sorted(judged - set(gated)), why


def reached(types, new, old):
    """Why a part there was before may reach one of the new `types` (`nodes/NAME`, `edges/NAME`), so
    that its scores may hang on it; None where none can. `new`: the texts, by path, of the files of
    those types and of the new nodes; `old`: those of every other file a score hangs on. A part reaches another by its name, or by what the check looks for over the whole
    library: the probe of an edge type, and the references of a node type and of those a source's type
    says check it (`checked_by`); what feeds an input is listed by name, by its type. What cannot
    be read for certain counts as reached."""
    names = {t.split("/")[1]: t for t in types}
    word = re.compile(rf"\b({'|'.join(names)})\b") if names else None
    for path, text in old.items():
        if word and (m := word.search(text)):
            return f"{path} names {names[m[1]]}"
    checking = set()
    for path, text in old.items():
        if path.startswith("crates/mr-parts/nodes/") and "checked_by" in text:
            pairs = re.findall(r"->\s*\(([^()]*)\)", " ".join(re.findall(r"checked_by\s*\{([^{}]*)\}", text)))
            given = [re.findall(r"(\w+)::\w+\s*(?:,|$)", p) for p in pairs]
            if not given or not all(given):
                return f"{path} says what checks it in a form not read"
            checking |= {w for g in given for w in g}
    for path, text in new.items():
        at = TYPE.match(path)
        if at and at[1] == "nodes" and not owner(path) and (w := sorted(checking & set(re.findall(r"\w+", text)))):
            return f"{path} names {w[0]}, by which a source's type says what checks it"
        # A node lies in its node type's directory, a reference and a probe each in the place saying so.
        if not owner(path) or not path.endswith(".rs"):
            continue
        if "/probes/" in path:
            stated, listed = re.search(r"probes: Some\((\d+)\)", text), re.search(r"inputs: vec!\[(.*?)\],\n", text, re.S)
            ports = re.findall(r"(\w+)::port\b", listed[1]) if listed else []
            if not stated or int(stated[1]) >= len(ports) or f"edges/{ports[int(stated[1])]}" not in types:
                return f"{path} is a probe not seen to be of a new edge type"
        if "/references/" in path and f"nodes/{at[2]}" not in types:
            return f"{path} is a reference of a node type there was"
    return None


def new_types(root, base):
    """What `choose` asks of the change from `base` about the node and edge types it adds: `types`
    and `reach` (see there)."""
    base, changed = since(root, base), paths(root, base)
    git = lambda *a: subprocess.run(["git", *a], cwd=root, capture_output=True, text=True, check=True).stdout
    there = lambda p: (root / p).is_file() and not git("ls-tree", base, "--", p)
    added = lambda d: there(f"{d}/contract.rs") or there(f"{d}/mod.rs")
    types = sorted({f"{m[1]}/{m[2]}" for p in changed if (m := TYPE.match(p)) and added(m[0].rstrip("/"))})
    if not types:
        return {}
    nodes = {owner(p) for p in changed if p.startswith(NODES) and p.endswith(".json") and there(p)}
    own = tuple(f"crates/mr-parts/{t}/" for t in types)
    files = git("ls-files", "--cached", "--others", "--exclude-standard", "--", *SCORED).split()
    texts = {f: (root / f).read_text(errors="replace") for f in files
             if not f.endswith(".md") and not TEST_FILE.match(f) and (root / f).is_file()}
    new = {f: t for f, t in texts.items() if f.startswith(own) or f.startswith(NODES) and owner(f, nodes.__contains__) in nodes}
    return {"types": types, "reach": reached(types, new, {f: t for f, t in texts.items() if f not in new})}


def since(root, base):
    """The commit a change is held against: `base`, else the merge base with origin/main."""
    return base or subprocess.run(["git", "merge-base", "HEAD", "origin/main"], cwd=root, capture_output=True,
                                  text=True, check=True).stdout.strip()


def paths(root, base):
    """The paths changed from `base` (tracked, against the working tree) and the untracked ones."""
    def git(*a):
        return subprocess.run(["git", *a], cwd=root, capture_output=True, text=True, check=True).stdout
    base = since(root, base)
    return sorted(set(git("diff", "--name-only", base).split())
                  | set(git("ls-files", "--others", "--exclude-standard").split()))


def named_by(root, name):
    """The files outside `name`'s own paths saying it as a word (docs and markdown aside, the
    records of other nodes, `judged_by` reads those, and the JSON of others, which name what they are compared
    with)."""
    r = subprocess.run(["git", "grep", "-l", "-w", "--untracked", "-e", name, "--", ".", ":!docs",
                        ":!*.md", f":!{NODES}*.json", ":!records/*/*.txt"],
                       cwd=root, capture_output=True, text=True)
    return [f for f in r.stdout.split() if owner(f, name.__eq__) != name]


def judged_by(root, name):
    """The nodes whose recorded scores are against `name`, itself aside."""
    r = subprocess.run(["git", "grep", "-l", "-F", "--untracked", "-e", f" vs {name} (", "--", "records/node-scores/*.txt"],
                       cwd=root, capture_output=True, text=True)
    return sorted({owner(f) for f in r.stdout.split()} - {name, None})


def unrecorded(name, said):
    """Whether the lines `said` of `name`'s run hold a score of it against another with no record
    yet (a reference against itself and a probe, scored through a technique, are recorded none;
    asked only where `name` has no record at all)."""
    return bool(re.search(rf"^guard: {name} vs (?!{name} )\S+ .*: no record yet;", said, re.M))


def self_check():
    """The choice over made path lists; 0 when each gives what it should."""
    # A node is a file of its type's directory, or a directory there; its place says what it is.
    d, shade = NODES, f"{NODES}shade/"
    scored = [*FALLBACK, "nodes", "references"]
    # (paths, (kind, arguments, gated, scored)), and the fallback where another is given.
    cases = [
        ([f"{shade}alpha.rs"], ("node", [], ["alpha"], [])),
        ([f"{shade}alpha.rs", "records/node-scores/alpha.txt", "records/fuzz-scores/alpha.txt"],
         ("node", [], ["alpha"], [])),
        ([f"{shade}tests/alpha.rs", f"{shade}beta.rs"], ("node", [], ["alpha", "beta"], [])),
        # A procedure, or a test of the type: no node's.
        ([f"{shade}tests/gone.rs", f"{shade}beta.rs"], ("fallback", [*FALLBACK, "linked", "nodes", "references"], ["beta"], [])),
        ([f"{shade}alpha.rs", "crates/mr-parts/src/lib.rs"], ("fallback", [*scored, "tables"], ["alpha"], [])),
        # A type arriving with its reference and a technique of it: both are gated by themselves.
        ([f"{shade}references/alpha.json", f"{shade}beta/mod.rs", "crates/mr-parts/nodes/new/contract.rs"],
         ("fallback", scored, ["alpha", "beta"], [])),
        (["records/node-scores/alpha.txt", "crates/mr-core/src/scoring.rs"], ("fallback", scored, [], [])),
        # A judge: what it judges is scored with it, not when its record alone changed; one both
        # touched and judged is gated whole.
        ([f"{shade}judge.rs"], ("node", [], ["judge"], ["alpha", "named"])),
        (["records/node-scores/judge.txt"], ("node", [], ["judge"], [])),
        ([f"{shade}judge.rs", f"{shade}alpha.rs"], ("node", [], ["alpha", "judge"], ["named"])),
        # Beside a fallback: scored too, but where it scores every one.
        ([f"{shade}judge.rs", f"{shade}named.rs"], ("fallback", [*FALLBACK, "spine"], ["judge", "named"], ["alpha"])),
        ([f"{shade}judge.rs", f"{shade}named.rs"],
         ("fallback", ["clippy", "test", "nodes", "spine"], ["judge", "named"], []), ["clippy", "test", "nodes"]),
        ([f"{shade}judge.rs", f"{shade}alpha.rs", "crates/mr-parts/pipelines/x.rs"], ("fallback", FALLBACK, ["alpha", "judge"], ["named"])),
        ([f"{shade}judge.rs", "crates/mr-core/src/scoring.rs"], ("fallback", scored, ["judge"], [])),
        ([f"{shade}apart.rs"], ("fallback", scored, ["apart"], [])),
        ([f"{shade}apart.rs"], ("fallback", ["clippy"], ["apart"], ["alpha", "gone"]), ["clippy"]),
        # What every score hangs on.
        (["crates/mr-core/src/scoring.rs"], ("fallback", scored, [], [])),
        (["crates/mr-testing/src/lib.rs"], ("fallback", scored, [], [])),
        (["crates/mr-parts/edges/lens/mod.rs"], ("fallback", scored, [], [])),
        (["crates/mr-parts/nodes/shade/contract.rs"], ("fallback", scored, [], [])),
        (["crates/mr-parts/apis/wgsl/mod.rs"], ("fallback", scored, [], [])),
        (["crates/mr-parts/pipelines/spine.rs"], ("fallback", FALLBACK, [], [])),
        # What holds the contract of its kind.
        (["crates/mr-parts/worlds/plain/mod.rs"], ("fallback", [*FALLBACK, "tables", "worlds"], [], [])),
        (["graphs/plain.rs"], ("fallback", [*FALLBACK, "graphs"], [], [])),
        (["crates/mr-editor/src/doc.rs"], ("fallback", FALLBACK, [], [])),
        (["crates/mr-parts/tests/spine.rs"], ("fallback", [*FALLBACK, "spine"], [], [])),
        # A test file removed: none to run.
        (["crates/mr-parts/tests/removed.rs", "crates/mr-parts/tests/spine.rs"], ("fallback", [*FALLBACK, "spine"], [], [])),
        ([f"{d}README.md"], ("fallback", FALLBACK, [], [])),
        (["records/node-scores/README.txt"], ("fallback", FALLBACK, [], [])),
        ([f"{shade}named.rs"], ("fallback", [*FALLBACK, "spine"], ["named"], [])),
        ([f"{shade}named.rs", f"{shade}alpha.rs"], ("fallback", [*FALLBACK, "spine"], ["alpha", "named"], [])),
        ([f"{shade}named.rs", "crates/mr-parts/src/lib.rs"], ("fallback", [*scored, "tables"], ["named"], [])),
        ([f"{shade}gone.rs"], ("fallback", [*FALLBACK, "tables"], [], [])),
        ([], ("none", [], [], [])),
    ]
    bad, tried = [], len(cases)
    holding = lambda where, new=False: {"worlds": ["tables", "worlds"], "src": ["tables"]}.get(where, ())
    for ps, want, *other in cases:
        got = choose(ps, lambda n: n != "gone",
                     lambda n: ["crates/mr-parts/tests/spine.rs", "pipelines/x.rs"] if n == "named" else [],
                     lambda n: {"judge": ["alpha", "named"], "apart": ["alpha", "gone"]}.get(n, []), *other,
                     there=lambda p: "removed" not in p, holding=holding)
        if got[:4] != want:
            bad.append(f"{ps}: {got[:4]}, not {want}")
    # A new type beside its reference: scored alone where nothing reaches it, else every one.
    new = [f"{shade}alpha.rs", "crates/mr-parts/nodes/fresh/contract.rs"]
    shared = "crates/mr-parts/nodes/shade/contract.rs"
    for ps, reach, want in [
        (new, None, ("fallback", [*FALLBACK, "references::held", "tables"], ["alpha"], [])),
        (new, "a file names it", ("fallback", [*scored, "tables"], ["alpha"], [])),
        # Beside it a type there was, changed, or what is shared.
        ([*new, shared], None, ("fallback", [*scored, "tables"], ["alpha"], [])),
        ([*new, "crates/mr-parts/edges/lens/mod.rs"], None, ("fallback", [*scored, "tables"], ["alpha"], [])),
        ([*new, "crates/mr-core/src/scoring.rs"], None, ("fallback", [*scored, "tables"], ["alpha"], [])),
    ]:
        kept = lambda where, new=False: ["references::held" if new else "nodes", "tables"] if where == "nodes" else ()
        got = choose(ps, lambda n: True, lambda n: [], lambda n: [], holding=kept, types=["nodes/fresh"], reach=reach)[:4]
        if got != want:
            bad.append(f"{ps}, reach {reach!r}: {got}, not {want}")
        tried += 1
    # Whether a part there was reaches a new type: (types, new files, files there were, whether).
    instance, edge, own = "crates/mr-parts/nodes/fresh/contract.rs", "crates/mr-parts/edges/light/mod.rs", f"{shade}references/alpha.rs"
    source = {"crates/mr-parts/nodes/source/contract.rs": "checked_by { (laid::Value) -> (contract::Value) }"}
    within, probing = f"{d}fresh/references/alpha.rs", f"{d}fresh/probes/alpha.rs"
    probe = lambda ty: f'inputs: vec![{ty}::port("a"), view::port("v")],\nprobes: Some(0),\n'
    for types, new, old, want in [
        (["nodes/fresh"], {instance: "takes", within: "known"}, {**source, shared: "another, freshly"}, False),
        # Named by a type, a node or shared code there was.
        (["nodes/fresh"], {instance: "takes"}, {shared: "use crate::nodes::fresh;"}, True),
        (["nodes/fresh"], {instance: "takes"}, {f"{shade}beta.rs": "crate::nodes::{fresh, tone}"}, True),
        (["edges/light"], {edge: "port"}, {"crates/mr-parts/src/lib.rs": "edges::light::port"}, True),
        # A reference of a type there was judges its techniques; a technique of it judges none.
        (["nodes/fresh"], {instance: "takes", own: "known"}, {}, True),
        (["nodes/fresh"], {instance: "takes", f"{shade}alpha.rs": "inputs"}, {}, False),
        # A type that a source's type there was says checks it.
        (["nodes/fresh"], {instance: "gives { breaches: contract::Value }"}, source, True),
        (["nodes/fresh"], {instance: "takes"}, {"crates/mr-parts/nodes/source/contract.rs": "checked_by: vec![]"}, True),
        # A probe of an edge type there was, of a new one, of one not read.
        (["nodes/fresh", "edges/light"], {instance: "takes", edge: "port", probing: probe("light")}, source, False),
        (["nodes/fresh", "edges/light"], {instance: "takes", edge: "port", probing: probe("lens")}, source, True),
        (["nodes/fresh", "edges/light"], {instance: "takes", probing: "inputs"}, source, True),
    ]:
        got = reached(types, new, old)
        if bool(got) != want:
            bad.append(f"reached {types} by {sorted(old)} or through {new}: {got!r}, not {want}")
        tried += 1
    lines = [("guard: alpha vs ref (cpu): no record yet; now 1/1", True),
             ("guard: alpha vs alpha (cpu): no record yet; now 1/1", False),
             ("guard: beta vs ref (cpu): no record yet; now 1/1", False),
             ("guard: alpha vs ref (cpu): equal to the record", False)]
    bad += [f"unrecorded {line!r}: not {want}" for line, want in lines if unrecorded("alpha", line) != want]
    print(f"changed --self-check: {'ok' if not bad else 'FAILED'} ({tried + len(lines)} cases)")
    for b in bad:
        print(f"  {b}")
    return 1 if bad else 0
