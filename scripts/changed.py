"""The gate a change needs, chosen from the paths it touches (`scripts/check.py changed`).

A component's own paths are its directory `crates/mr-parts/components/NAME/` (its `mod.rs`
there is its registration: build.rs finds every such directory) and its score records
`records/*/NAME.txt` (a record file holds its component's keys alone). A change whose every path
is some components' own is gated by `component NAME` for each of them, when each is
self-contained: its `mod.rs` exists, and no file outside its own paths says its name as a word
(a program, test, script or other part naming it depends on it, so a change to it can break what
`component NAME` does not run; documentation, `docs/` and markdown, runs nothing and is not
read). Anything else takes the fallback, with `references` (every score) where a path lies under
`SCORED`, code every score hangs on (but not where all that does is a new node or edge type, which
no score there was before can hang on: `reached`), and the test files that hold the contract of the kind of part it
lies in (`KEPT`; contract.py `holding` reads them from the kind's table), `graphs` for a graph kept as
source. Beside the fallback too, `component N` runs for each
component touched or added (a path of its directory changed, its mod.rs there; where every path
is components' own, a record alone counts), so it checks no less than the shortcut would; and
where every path is components' own but some are named elsewhere, the test files that name
them (found by the same search) are run.
A component so gated that has no record (`unrecorded`) fails the gate: nothing would be there to
compare with next time.
The components a changed one judges, whose recorded scores (`records/node-scores/N.txt`) hold a
key ` vs NAME (`, hang on it by those scores alone: whatever the gate, each not gated itself is
scored against its record, all in one run, unless `references` is run, which scores every one
(as it is where a judged one has no directory among the components: a generator of an edge
type). The work is a component's own checks, the scores of what it judges and the tests naming
it."""
import re
import subprocess

COMPONENTS = "crates/mr-parts/components/"
OWN = re.compile(rf"^{re.escape(COMPONENTS)}([a-z][a-z0-9_]*)/|^records/[^/]+/([a-z][a-z0-9_]*)\.txt$")
FALLBACK = ["clippy", "test", "units", "binding"]
# The scheduler, compiler and checker, what tests share, and what components' code is made of.
SCORED = ("crates/mr-core/", "crates/mr-testing/",
          *(f"crates/mr-parts/{d}/" for d in ("src", "edges", "nodes", "apis", "build")))
# Where the library's other kinds of thing lie, whose contracts have tables; `src`: what they share.
KEPT = re.compile(r"^crates/mr-parts/(nodes|edges|apis|worlds|programs|src)/")
# A node or edge type's directory.
TYPE = re.compile(r"^crates/mr-parts/(nodes|edges)/([a-z][a-z0-9_]*)/")
TEST_FILE = re.compile(r"^(?:crates/[^/]+/)?tests/([^/]+)\.rs$")


def owner(path):
    """The component whose own path `path` is, or None."""
    m = OWN.match(path)
    return m and (m[1] or m[2])


def choose(paths, exists, named_by, judged_by, fallback=FALLBACK, there=lambda path: True,
           holding=lambda where, new=False: (), types=(), reach=None):
    """(kind, check.py arguments, components to gate, components to score, reason) for the changed
    `paths`: kind `component` (no arguments), `fallback` (its arguments `fallback` and the test
    files the change asks for), or `none`. To score: those a changed one judges, neither gated
    nor scored by the arguments. `exists(name)`: its mod.rs is there; `named_by(name)`: the files
    outside its own paths saying its name (empty if none); `judged_by(name)`: the components whose
    recorded scores are against it; `there(path)`: the file is there (a test file removed is not
    asked for); `holding(where)`: the test files holding the contract of what lies there (`KEPT`), and
    `holding(where, True)`: what a new type there is held to where new parts alone reach it;
    `types`: the directories (`nodes/NAME`) of the node and edge types the change adds; `reach`: why a
    part there was before may reach one of them, None where none does (`reached`)."""
    if not paths:
        return "none", [], [], [], "nothing changed"
    names = sorted({owner(p) for p in paths if owner(p)})
    outside = [p for p in paths if not owner(p)]
    # What a changed component judges: a record alone changed changes no judge.
    judged = {j for n in names if any(p.startswith(f"{COMPONENTS}{n}/") for p in paths) for j in judged_by(n)}
    # One in no directory of components (a generator of an edge type) has no `component NAME`.
    apart = sorted(j for j in judged if not exists(j))
    why, naming = None, set()
    if outside:
        why = f"{outside[0]} lies in no component" + (f" ({len(outside) - 1} more)" if len(outside) > 1 else "")
    else:
        for n in names:
            if not exists(n):
                why = f"component {n} has no mod.rs (removed or not a component)"
                break
            if by := named_by(n):
                naming |= {m[1] for f in by if (m := TEST_FILE.match(f))}
                why = why or f"component {n} is named outside its own paths, by {by[0]}"
        if apart and why is None:
            why = f"{', '.join(names)} judging {', '.join(apart)}, no component's directory"
        if why is None:
            return "component", [], names, sorted(judged - set(names)), f"every path is own to {', '.join(names)}, named nowhere else"
    # A type of its own: nothing scored before hangs on it, and what is new is gated by itself.
    alone = lambda p: reach is None and (m := TYPE.match(p)) and f"{m[1]}/{m[2]}" in types
    if types:
        why += f"; new {', '.join(types)}: " + (f"every score, as {reach}" if reach else "reached by new parts alone")
    # A record alone beside other paths touches no component (re-recording is no change to one).
    gated = [n for n in names if exists(n)
             and (not outside or any(p.startswith(f"{COMPONENTS}{n}/") for p in paths))]
    touched = sorted({m[1] for p in paths if (m := TEST_FILE.match(p)) and there(p)} | naming
                     | {t for p in paths if (m := KEPT.match(p)) for t in (holding(m[1], True) if alone(p) else holding(m[1]))}
                     # One removed: what is left of it (its record) breaks the tables' promises.
                     | {t for n in names if not exists(n) for t in holding("src")}
                     | ({"graphs"} if any(p.startswith("graphs/") for p in paths) else set())
                     | ({"references"} if apart or any(p.startswith(SCORED) and not alone(p) for p in paths) else set()))
    # A test named alone runs with its file where that is asked for.
    touched = [t for t in touched if "::" not in t or t.split("::")[0] not in (*touched, *fallback)]
    more = [t for t in touched if t not in FALLBACK and t not in fallback] if "test" in fallback else []
    args = [*fallback, *more]
    every = "test" in args and "references" in args
    return "fallback", args, gated, [] if every else sorted(judged - set(gated)), why


def reached(types, new, old):
    """Why a part there was before may reach one of the new `types` (`nodes/NAME`, `edges/NAME`), so
    that its scores may hang on it; None where none can. `new`: the texts, by path, of the files of
    those types and of the new components; `old`: those of every other file a score hangs on. A part reaches another by its name, or by what the check looks for over the whole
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
        if (m := TYPE.match(path)) and m[1] == "nodes" and (w := sorted(checking & set(re.findall(r"\w+", text)))):
            return f"{path} names {w[0]}, by which a source's type says what checks it"
        states = lambda meaning: re.search(rf'\(\s*"\w+"\s*,\s*"{meaning}"\s*\)', text)
        if states("probe"):
            at, listed = re.search(r"probes: Some\((\d+)\)", text), re.search(r"inputs: vec!\[(.*?)\],\n", text, re.S)
            ports = re.findall(r"(\w+)::port\b", listed[1]) if listed else []
            if not at or int(at[1]) >= len(ports) or f"edges/{ports[int(at[1])]}" not in types:
                return f"{path} is a probe not seen to be of a new edge type"
        # (A component delegating to a declaration elsewhere states its type itself.)
        if path.startswith(COMPONENTS) and path.endswith("/mod.rs"):
            of = re.search(r"pub type Is<'\w+> = (?:crate::nodes::)?(\w+)::", text)
            if not (of and f"nodes/{of[1]}" in types) and (states("reference") or "::reference()" in text):
                return f"{path} is a reference not seen to be of a new node type"
    return None


def new_types(root, base):
    """What `choose` asks of the change from `base` about the node and edge types it adds: `types`
    and `reach` (see there)."""
    base, changed = since(root, base), paths(root, base)
    git = lambda *a: subprocess.run(["git", *a], cwd=root, capture_output=True, text=True, check=True).stdout
    added = lambda d: (root / d / "mod.rs").is_file() and not git("ls-tree", base, "--", d)
    types = sorted({f"{m[1]}/{m[2]}" for p in changed if (m := TYPE.match(p)) and added(m[0].rstrip("/"))})
    if not types:
        return {}
    components = sorted({m[1] for p in changed if (m := OWN.match(p)) and m[1] and added(f"{COMPONENTS}{m[1]}")})
    own = tuple([f"crates/mr-parts/{t}/" for t in types] + [f"{COMPONENTS}{c}/" for c in components])
    files = git("ls-files", "--cached", "--others", "--exclude-standard", "--", *SCORED, COMPONENTS).split()
    texts = {f: (root / f).read_text(errors="replace") for f in files
             if not f.endswith(".md") and not TEST_FILE.match(f) and (root / f).is_file()}
    new = {f: t for f, t in texts.items() if f.startswith(own)}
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
    """The files outside `name`'s own paths saying it as a word (docs and markdown aside, and the
    records of other components: `judged_by` reads those)."""
    r = subprocess.run(["git", "grep", "-l", "-w", "--untracked", "-e", name, "--", ".", ":!docs",
                        ":!*.md", f":!{COMPONENTS}{name}", ":!records/*/*.txt"],
                       cwd=root, capture_output=True, text=True)
    return r.stdout.split()


def judged_by(root, name):
    """The components whose recorded scores are against `name`, itself aside."""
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
    d = COMPONENTS
    references = [*FALLBACK, "references"]
    # (paths, (kind, arguments, gated, scored)), and the fallback where another is given.
    cases = [
        ([f"{d}alpha/mod.rs"], ("component", [], ["alpha"], [])),
        ([f"{d}alpha/mod.rs", "records/node-scores/alpha.txt", "records/fuzz-scores/alpha.txt"],
         ("component", [], ["alpha"], [])),
        ([f"{d}alpha/tests.rs", f"{d}beta/mod.rs"], ("component", [], ["alpha", "beta"], [])),
        ([f"{d}alpha/mod.rs", "crates/mr-parts/src/lib.rs"], ("fallback", [*references, "tables"], ["alpha"], [])),
        # A type arriving with its reference and a technique of it: both are gated by themselves.
        ([f"{d}alpha/mod.rs", f"{d}beta/mod.rs", "crates/mr-parts/nodes/new.rs"],
         ("fallback", references, ["alpha", "beta"], [])),
        (["records/node-scores/alpha.txt", "crates/mr-core/src/check.rs"], ("fallback", references, [], [])),
        # A judge: what it judges is scored with it, not when its record alone changed; one both
        # touched and judged is gated whole.
        ([f"{d}judge/mod.rs"], ("component", [], ["judge"], ["alpha", "named"])),
        (["records/node-scores/judge.txt"], ("component", [], ["judge"], [])),
        ([f"{d}judge/mod.rs", f"{d}alpha/mod.rs"], ("component", [], ["alpha", "judge"], ["named"])),
        # Beside a fallback: scored too, but where it scores every one.
        ([f"{d}judge/mod.rs", f"{d}named/mod.rs"], ("fallback", [*FALLBACK, "spine"], ["judge", "named"], ["alpha"])),
        ([f"{d}judge/mod.rs", f"{d}named/mod.rs"],
         ("fallback", ["clippy", "test", "references", "spine"], ["judge", "named"], []), ["clippy", "test", "references"]),
        ([f"{d}judge/mod.rs", f"{d}alpha/mod.rs", "crates/mr-parts/programs/x.rs"], ("fallback", FALLBACK, ["alpha", "judge"], ["named"])),
        ([f"{d}judge/mod.rs", "crates/mr-core/src/check.rs"], ("fallback", references, ["judge"], [])),
        ([f"{d}apart/mod.rs"], ("fallback", references, ["apart"], [])),
        ([f"{d}apart/mod.rs"], ("fallback", ["clippy"], ["apart"], ["alpha", "gone"]), ["clippy"]),
        # What every score hangs on.
        (["crates/mr-core/src/check.rs"], ("fallback", references, [], [])),
        (["crates/mr-testing/src/lib.rs"], ("fallback", references, [], [])),
        (["crates/mr-parts/edges/lens/mod.rs"], ("fallback", references, [], [])),
        (["crates/mr-parts/nodes/shade/mod.rs"], ("fallback", references, [], [])),
        (["crates/mr-parts/apis/wgsl/mod.rs"], ("fallback", references, [], [])),
        (["crates/mr-parts/programs/spine.rs"], ("fallback", FALLBACK, [], [])),
        # What holds the contract of its kind.
        (["crates/mr-parts/worlds/plain/mod.rs"], ("fallback", [*FALLBACK, "tables", "worlds"], [], [])),
        (["graphs/plain.rs"], ("fallback", [*FALLBACK, "graphs"], [], [])),
        (["crates/mr-editor/src/doc.rs"], ("fallback", FALLBACK, [], [])),
        (["crates/mr-parts/tests/spine.rs"], ("fallback", [*FALLBACK, "spine"], [], [])),
        # A test file removed: none to run.
        (["crates/mr-parts/tests/removed.rs", "crates/mr-parts/tests/spine.rs"], ("fallback", [*FALLBACK, "spine"], [], [])),
        ([f"{d}README.md"], ("fallback", FALLBACK, [], [])),
        (["records/node-scores/README.txt"], ("fallback", FALLBACK, [], [])),
        ([f"{d}named/mod.rs"], ("fallback", [*FALLBACK, "spine"], ["named"], [])),
        ([f"{d}named/mod.rs", f"{d}alpha/mod.rs"], ("fallback", [*FALLBACK, "spine"], ["alpha", "named"], [])),
        ([f"{d}named/mod.rs", "crates/mr-parts/src/lib.rs"], ("fallback", [*references, "tables"], ["named"], [])),
        ([f"{d}gone/mod.rs"], ("fallback", [*FALLBACK, "tables"], [], [])),
        ([], ("none", [], [], [])),
    ]
    bad, tried = [], len(cases)
    holding = lambda where, new=False: {"worlds": ["tables", "worlds"], "src": ["tables"]}.get(where, ())
    for ps, want, *other in cases:
        got = choose(ps, lambda n: n != "gone",
                     lambda n: ["crates/mr-parts/tests/spine.rs", "programs/x.rs"] if n == "named" else [],
                     lambda n: {"judge": ["alpha", "named"], "apart": ["alpha", "gone"]}.get(n, []), *other,
                     there=lambda p: "removed" not in p, holding=holding)
        if got[:4] != want:
            bad.append(f"{ps}: {got[:4]}, not {want}")
    # A new type beside its reference: scored alone where nothing reaches it, else every one.
    new = [f"{d}alpha/mod.rs", "crates/mr-parts/nodes/fresh/mod.rs"]
    shared = "crates/mr-parts/nodes/shade/mod.rs"
    for ps, reach, want in [
        (new, None, ("fallback", [*FALLBACK, "references::held", "tables"], ["alpha"], [])),
        (new, "a file names it", ("fallback", [*references, "tables"], ["alpha"], [])),
        # Beside it a type there was, changed, or what is shared.
        ([*new, shared], None, ("fallback", [*references, "tables"], ["alpha"], [])),
        ([*new, "crates/mr-parts/edges/lens/mod.rs"], None, ("fallback", [*references, "tables"], ["alpha"], [])),
        ([*new, "crates/mr-core/src/check.rs"], None, ("fallback", [*references, "tables"], ["alpha"], [])),
    ]:
        kept = lambda where, new=False: ["references::held" if new else "references", "tables"] if where == "nodes" else ()
        got = choose(ps, lambda n: True, lambda n: [], lambda n: [], holding=kept, types=["nodes/fresh"], reach=reach)[:4]
        if got != want:
            bad.append(f"{ps}, reach {reach!r}: {got}, not {want}")
        tried += 1
    # Whether a part there was reaches a new type: (types, new files, files there were, whether).
    node, edge, own = "crates/mr-parts/nodes/fresh/mod.rs", "crates/mr-parts/edges/light/mod.rs", f"{d}alpha/mod.rs"
    source = {"crates/mr-parts/nodes/source/mod.rs": "checked_by { (laid::Value) -> (contract::Value) }"}
    of = lambda ty, more: f"pub type Is<'s> = crate::nodes::{ty}::T<'s>;\n{more}"
    probe = lambda ty: of("fresh", f'inputs: vec![{ty}::port("a"), view::port("v")],\nmeta: &[("is", "probe")],\nprobes: Some(0),\n')
    is_reference = 'meta: &[("is", "reference")]'
    for types, new, old, want in [
        (["nodes/fresh"], {node: "takes", own: of("fresh", is_reference)}, {**source, shared: "another, freshly"}, False),
        # Named by a type, a component or shared code there was.
        (["nodes/fresh"], {node: "takes"}, {shared: "use crate::nodes::fresh;"}, True),
        (["nodes/fresh"], {node: "takes"}, {f"{d}beta/mod.rs": "crate::nodes::{fresh, tone}"}, True),
        (["edges/light"], {edge: "port"}, {"crates/mr-parts/src/lib.rs": "edges::light::port"}, True),
        # A reference of a type there was judges its techniques; written here or declared elsewhere.
        (["nodes/fresh"], {node: "takes", own: of("shade", is_reference)}, {}, True),
        (["nodes/fresh"], {node: "takes", own: of("shade", "crate::edges::light::reference()")}, {}, True),
        (["nodes/fresh"], {node: "takes", own: of("shade", "tested: mr_core::tested_by(crate::parts::Shade::Plain),")}, {}, False),
        # A type that a source's type there was says checks it.
        (["nodes/fresh"], {node: "gives { breaches: contract::Value }"}, source, True),
        (["nodes/fresh"], {node: "takes"}, {"crates/mr-parts/nodes/source/mod.rs": "checked_by: vec![]"}, True),
        # A probe of an edge type there was, of a new one, of one not read.
        (["nodes/fresh", "edges/light"], {node: "takes", edge: "port", own: probe("light")}, source, False),
        (["nodes/fresh", "edges/light"], {node: "takes", edge: "port", own: probe("lens")}, source, True),
        (["nodes/fresh", "edges/light"], {node: "takes", own: of("fresh", '("is", "probe")')}, source, True),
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
