#!/usr/bin/env python3
"""A new part to be written in place: a node's skeleton from its type, roles and edge types, or a copy of
an existing part (a component, a node type, a world or a program) to rewrite.

  scripts/new_component.py NAME --type TYPE [--takes ROLE[:EDGE][?] ..] [--gives ROLE[:EDGE] ..]
                           [--reference NODE | --untested] [--apis scalar,wgsl] [--new] [--dry-run]
  scripts/new_component.py NAME --like PATTERN [--dry-run]       a component
  scripts/new_component.py NAME --like KIND/PATTERN [--dry-run]  KIND: nodes, worlds or programs
  scripts/new_component.py --self-check [build]                  see below

`--type` (scripts/skeleton.py) writes a node of TYPE: what its contract says every node takes and gives,
read from its `node_type!`, and the node's own inputs and outputs by `--takes` and `--gives`, `?` after an
input it does without; a role's edge type is the type's to say, `:EDGE` that of a role new to it
(quote these: `'colour:field<Rgb>'`); its function with a parameter per input, a
place for its code in each API of `--apis` whose code is text, and one for its answer to each corner case.
`--reference`: the reference it is compared with, one of the type's; `--untested`: none. A type, role, edge
type, reference or API that is not there is refused, naming the nearest that is. `--new`: a role the type
lacks is meant, the line its declaration then needs being printed; or TYPE is, whose declaration is written
too, from the same inputs (one with `?` no node is required to have) and outputs, NAME being its reference with two
known answers to fill in. The marks are those of a copy, below, and the steps that follow are printed alike.

`--self-check`: each component gives a copy code to rewrite or is refused, what is asked for wrongly of
`--type` is refused, and a skeleton of each node type, and of a type there is not, is marked. `build`: these
skeletons compile, all in one build of a copy of the library under target/skeletons.

`--like` copies `crates/mr-parts/components/PATTERN/` to `crates/mr-parts/components/NAME/`, renames
PATTERN's name in it (the word `PATTERN` and its CamelCase form, as the binding rule reads
names), and marks with a comment every place holding PATTERN's own algorithm or statement,
left in place so the copy builds and passes PATTERN's checks until rewritten, each mark saying
its kind (a component that is but a call of a declaration in an edge type's directory, whose generator
shares it, is copied from there, where its code is; where that cannot be taken apart from its generator, the script
refuses and names the components of the node type that can be copied): `// NEW(NAME) code:` a code place (every function body, text code `const ...: &str`),
`// NEW(NAME) doc:` a statement in words (the module doc, the component's doc), `// NEW(NAME)
fact:` a fact of the component (`component()`, cases, regions), `// NEW(NAME) test:` a unit
test. Of a reference, what makes it one stays behind: its known answers and the fact `reference`
(the copy is a technique). Then prints the steps that follow, read from the procedure's own page
(docs/architecture/procedures/), and of a component the parts each port of the node type gives or reads in
the type's other techniques (a technique giving fewer than the others cannot stand in their
place in a structure whose readers read them), by the test `the_parts_of_its_type` of
tests/component.rs (a build of that test where it is not built yet). Nothing outside the new directory is
written. Of the other kinds the copy is renamed and marked alike; an edge type or an API is written by hand, as its page says. A mark left standing fails `binding` and
`check.py changed`. `--dry-run`: prints the plan, writes nothing."""
import argparse
import os
import pathlib
import re
import subprocess
import sys

import skeleton

ROOT = pathlib.Path(__file__).resolve().parents[1]
PARTS = ROOT / "crates/mr-parts"
KINDS = ("components", "nodes", "edges", "apis", "worlds")
PAGES = {"components": "add-component", "nodes": "add-node-type", "worlds": "add-world", "programs": "add-program"}  # what is copied, by its procedure

# What the generator of an edge type shares with a component: the component is a call of it, beside
# the reference it names where it is a technique, and the generator, below it, it again stated a
# generator.
TESTED = r"tested: mr_core::tested_by\(crate::parts::\w+::\w+\),"
CALL = re.compile(r"pub fn component\(\) -> (?:mr_core::)?Component \{\n"
                  rf"(?:    (?:mr_core::)?Component \{{\n        ({TESTED})\n        \.\.|    )"
                  r"crate::([\w:]+)::(\w+)\(\)\n(?:    \}\n)?\}\n")
DOC = r"(?:///.*\n)*"
GENERATOR = re.compile(DOC + r'pub fn component\(\) -> Component \{\n    Component \{ meta: &\[\("is", "generator"\)\], \.\.(\w+)\(\) \}\n\}\n')


def declared(component):
    """Where the code of `component` is: (its directory, the function there declaring it: None where it
    is the component's own `component()`); None where it is a call of what cannot be copied as it is."""
    own = PARTS / "components" / component
    call = CALL.search((own / "mod.rs").read_text())
    if not call:
        return own, None
    there = PARTS / call[2].replace("::", "/")
    text = (there / "mod.rs").read_text() if (there / "mod.rs").is_file() else ""
    made = GENERATOR.search(text)
    return (there, call[3]) if made and made[1] == call[3] and f"\npub fn {call[3]}() -> Component {{\n" in text else None


def type_of(component):
    """The node type `component` states."""
    m = re.search(r"pub type Is<'\w+> = (?:crate::nodes::)?(\w+)::", (PARTS / "components" / component / "mod.rs").read_text())
    return m and m[1]


def alone(text, function, component):
    """The `text` of a declaration by `function` shared with a generator, as `component`'s own: the
    generator away, what declares it named as a component's is, and naming the reference it names."""
    text = GENERATOR.sub("", text)
    text = re.sub(rf"^{DOC}pub fn {function}\(\) -> Component", "pub fn component() -> Component", text, flags=re.M).rstrip("\n") + "\n"
    tested = CALL.search((PARTS / "components" / component / "mod.rs").read_text())[1]
    return naming(text, tested) if tested else text


def naming(text, tested):
    """`text` of a component, its declaration stating `tested`."""
    head, body = text.split("pub fn component()", 1)
    return head + "pub fn component()" + body.replace("\n    Component {\n", f"\n    Component {{\n        {tested}\n", 1)


def camel(n):
    return "".join(w.capitalize() for w in n.split("_"))


def judged(reference):
    """What a technique compared with `reference` states."""
    of = re.search(r"pub type Is<'\w+> = .*?(\w+)<", (PARTS / "components" / reference / "mod.rs").read_text())
    return f"tested: mr_core::tested_by(crate::parts::{of[1]}::{camel(reference)}),"


def technique(text, reference):
    """The `text` of `reference` as a technique's compared with it: without its known answers."""
    if m := re.search(r"known_maker\((\w+)\),\n", text):
        # Answers of the file's own.
        text = re.sub(rf"^{DOC}fn {m[1]}\(\).*?^\}}\n\n|^use mr_core::known::.*?;\n", "", text, flags=re.M | re.S)
    text = re.sub(r"^mod known;\n+|^ *known: mr_core::known_maker\(.*\),\n", "", text, flags=re.M)
    return re.sub(r'meta: &\[\("is", "reference"\).*?\],', lambda _: judged(reference), text)


def self_check():
    """Each component gives a copy its own code: no call of a declaration elsewhere, one declaration, no
    generator's; or is refused. 0 when all do."""
    bad, refused = [], []
    names = [c.parent.name for c in sorted((PARTS / "components").glob("*/mod.rs"))]
    for n in names:
        if (found := declared(n)) is None:
            refused.append(n)
            continue
        text = (found[0] / "mod.rs").read_text()
        text = alone(text, found[1], n) if found[1] else text
        named = re.search(TESTED, (PARTS / "components" / n / "mod.rs").read_text())
        if CALL.search(text) or text.count("pub fn component()") != 1 or '("is", "generator")' in text or (named and text.count(named[0]) != 1):
            bad.append(n)
        # A reference's copy names it, and is one no more.
        if '("is", "reference")' in text and ('("is", "reference")' in (made := technique(text, n)) or made.count(judged(n)) != 1):
            bad.append(n)
    print(f"new_component --self-check: {'ok' if not bad else 'FAILED: ' + ', '.join(bad)} "
          f"({len(names)} components, refused: {', '.join(refused) or 'none'})")
    return 1 if bad or len(refused) == len(names) else 0


def steps(page, named):
    """The steps of the procedure `page` after the first, which this script is, NAME being `named`."""
    text = (ROOT / f"docs/architecture/procedures/{page}.md").read_text()
    said = text[text.index("\n2. ") + 1:text.index("**Never.**")].rstrip()
    said = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", said)
    return said.replace("NAME", named) if named else said


def follow(page, name, where, named):
    print(f"""
The steps that follow (docs/architecture/procedures/{page}.md; the marks: grep -rn 'NEW({name})' {where}):

{steps(page, named)}""")


def ports(pattern):
    """The parts each port of the node type of the component `pattern` gives or reads in the type's techniques, as
    tests/component.rs `the_parts_of_its_type` prints them; or why not."""
    env = {**os.environ, "MR_CHECK_COMPONENT": pattern}
    r = subprocess.run(["cargo", "test", "-q", "--workspace", "--profile", "verify", "--test", "parts_tests", "--",
                        "--ignored", "--exact", "--nocapture", "component::the_parts_of_its_type"],
                       cwd=ROOT, env=env, capture_output=True, text=True)
    lines = [l for l in r.stdout.splitlines() if l.startswith("parts: ")]
    if r.returncode != 0 or not lines:
        return f"(not found: `cargo test --test parts_tests component::the_parts_of_its_type` failed; {(r.stdout + r.stderr)[-300:]})"
    return "\n".join(" " + l.removeprefix("parts: ") for l in lines)


def tell_parts(parts):
    print(f"""
The parts of its node type's ports, per technique of the type (`gives`, `carries` an input's
parts; `reads` on inputs): a technique giving fewer parts than the others cannot stand in
their place where a reader reads them (a hit without orientation where shading reads it):
{parts}""")


def free(name):
    """Refuses a `name` that is none, or that another part has: code elsewhere says it as a name, which breaks
    the binding rule."""
    if not re.fullmatch(r"[a-z][a-z0-9_]*", name):
        sys.exit(f"`{name}`: a name is lower snake case (it becomes a module)")
    if taken := [k for k in KINDS if (PARTS / k / name).exists()] + ["programs"] * (PARTS / "programs" / f"{name}.rs").exists():
        sys.exit(f"`{name}`: already a part ({', '.join(taken)})")


def from_type(a):
    """The skeleton `--type` asks for, written, and what follows told."""
    there = a.type in skeleton.contracts()
    if not there and a.new:
        free(a.type)
        if a.type == a.name:
            sys.exit(f"`{a.name}`: a node type and a node of it have a name each")
    try:
        files, declare = skeleton.made(a.name, a.type, a.takes, a.gives, a.reference, a.untested, a.apis, a.new)
    except skeleton.Refused as r:
        sys.exit(str(r))
    # Of the library as it is, before the skeleton is in it.
    parts = ports(a.reference) if a.reference and not a.dry_run else ""
    for path, text in files.items():
        if not a.dry_run:
            skeleton.written(PARTS / path, text.encode())
        print(f"{'would make' if a.dry_run else 'made'} {(PARTS / path).relative_to(ROOT)}: {text.count(f'// NEW({a.name}) ')} places marked `// NEW({a.name}) KIND:`")
    text = {}
    for file, side, roles in declare:
        text[file], line = skeleton.declaring(text.get(file, file.read_text()), side, roles)
        print(f"to write in {file.relative_to(ROOT)}, after `{skeleton.SIDES[side][0]}` (in place of the `roles` there, if any): `{line}`")
    if parts:
        tell_parts(parts)
    where = " ".join(sorted({str((PARTS / p).parent.relative_to(ROOT)) for p in files}))
    follow("add-component" if there else "add-node-type", a.name, where, a.name if there else None)


if sys.argv[1:] == ["--self-check"]:
    bad = skeleton.self_check()
    print(f"new_component --type --self-check: {'ok' if not bad else 'FAILED: ' + '; '.join(bad)} ({len(skeleton.contracts())} node types)")
    sys.exit(self_check() or bool(bad))
if sys.argv[1:] == ["--self-check", "build"]:
    bad = skeleton.build()
    print("new_component --self-check build: " + ("ok" if not bad else "FAILED:\n" + "\n".join(bad[:20])))
    sys.exit(bool(bad))
asked = argparse.ArgumentParser(add_help=False)
asked.add_argument("name")
way = asked.add_mutually_exclusive_group(required=True)
way.add_argument("--like")
way.add_argument("--type")
asked.add_argument("--takes", nargs="+", default=[])
asked.add_argument("--gives", nargs="+", default=[])
compared = asked.add_mutually_exclusive_group()
compared.add_argument("--reference")
compared.add_argument("--untested", action="store_true")
asked.add_argument("--apis", type=lambda said: said.split(","))
asked.add_argument("--new", action="store_true")
asked.add_argument("--dry-run", action="store_true")
if {"-h", "--help"} & set(sys.argv[1:]) or not sys.argv[1:]:
    sys.exit(__doc__)
asked.usage = "scripts/new_component.py NAME --type TYPE .. | NAME --like PATTERN (--help: all of it)"
args = asked.parse_args()
name, pattern, dry = args.name, args.like, args.dry_run
free(name)
if args.type:
    sys.exit(from_type(args))
if args.takes or args.gives or args.reference or args.untested or args.new or args.apis:
    sys.exit("`--like` copies what PATTERN states: `--takes`, `--gives`, `--reference`, `--untested`, `--apis` and `--new` go with `--type`")
kind, _, pattern = pattern.rpartition("/")
kind = kind or "components"
if kind not in PAGES:
    sys.exit(f"`{kind}`: copied are {', '.join(PAGES)}; the others: docs/architecture/procedures/README.md")
one_file = kind == "programs"
src = PARTS / kind / (f"{pattern}.rs" if one_file else pattern)
if not (src if one_file else src / "mod.rs").is_file():
    sys.exit(f"`{pattern}`: no {src.relative_to(ROOT)}")
dst = PARTS / kind / (f"{name}.rs" if one_file else name)


function = None
if kind == "components":
    if (found := declared(pattern)) is None:
        others = [c.parent.name for c in sorted((PARTS / "components").glob("*/mod.rs")) if c.parent.name != pattern]
        alike = [c for c in others if type_of(c) == type_of(pattern) and declared(c)]
        sys.exit(f"`{pattern}`: its code lies in an edge type's directory, one with its generator's, so there is nothing "
                 f"to copy and rewrite; of its node type `{type_of(pattern)}` can be copied: {', '.join(alike) or 'none'}")
    src, function = found


def renamed(text):
    """`text` with the pattern's name the new one, but in saying which reference it is tested by."""
    kept = re.findall(TESTED, text)
    said = re.split(TESTED, text)
    return "".join(a + b for a, b in zip(map(named, said), [*kept, ""]))


def named(text):
    if function:
        # Its type names are the edge type's to say, not the component's.
        return re.sub(rf"\b({re.escape(pattern)}|{re.escape(src.name)})\b", name, text)
    text = re.sub(rf"(?<![\w]){re.escape(pattern)}(?![\w])", name, text)
    return re.sub(rf"(?<![\w]){re.escape(camel(pattern))}(?=[A-Z_]|\b)", camel(name), text)


MARK = f"// NEW({name})"


def marked(text):
    """`text` with a mark before each place holding the pattern's own algorithm or statement."""
    out, marks = [], []
    lines = text.splitlines(keepends=True)
    in_test = False
    for i, line in enumerate(lines):
        t = line.strip()
        ind = line[: len(line) - len(line.lstrip())]
        if t.startswith("#[cfg(test)]"):
            in_test = True
        what = None
        if i == 0 and t.startswith("//!"):
            what = "doc", "the module doc below: say what this technique is"
        elif re.match(r"(pub(\(crate\))? )?const \w+: &str = ", t):
            what = "code", "code an API reads (WGSL text, or the path of the scalar function): rewrite"
        elif re.match(r"(pub(\(crate\))? )?fn component\(\)", t):
            what = "fact", "the component's ports, knobs, functions and facts: state this technique's (cases, regions, knobs, apis, loss)"
        elif re.match(r"(pub fn world\(\)|mr_core::node_type! )", t):
            what = "fact", "what it declares: state its own"
        elif re.match(r"(pub(\(crate\))? )?(const )?fn \w+", t) and not in_test:
            what = "code", "the pattern's code: rewrite, or keep where it is the same"
        elif t.startswith("cases:") or t.startswith("regions:"):
            what = "fact", "a fact of the pattern: true of this technique?"
        elif re.match(r"\.\.(Component::new|filler|voxeliser)\(", t) and i + 1 < len(lines):
            what = "doc", "the component's doc (next line): say what it does (lossy by design or rounding otherwise than its reference: the fact `loss`)"
        elif t.startswith("fn it_") or (in_test and re.match(r"fn \w+\(\)", t)):
            what = "test", "a unit test of the pattern: keep its form, compare with the reference (crate::same_bits)"
        if what:
            out.append(f"{ind}{MARK} {what[0]}: {what[1]}\n")
            marks.append(what[0])
        out.append(line)
    return "".join(out), marks



parts = ports(pattern) if kind == "components" else ""
reference = kind == "components" and '("is", "reference")' in (src / "mod.rs").read_text()
files = [src] if one_file else sorted(p for p in src.rglob("*") if p.is_file() and not (reference and p.name == "known.rs"))
plan = []
for f in files:
    rel = f.relative_to(src)
    text = f.read_text()
    text = alone(text, function, pattern) if function and rel == pathlib.Path("mod.rs") else text
    new = renamed(technique(text, pattern) if reference else text)
    if f.suffix == ".rs":
        new, marks = marked(new)
        plan.append((rel, marks, text.count("\n")))
    if not dry:
        to = dst if one_file else dst / rel
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_text(new)

print(f"{'would make' if dry else 'made'} {dst.relative_to(ROOT)} from {src.relative_to(ROOT)} ({len(files)} files)")
KINDS_OF_MARK = ("code", "doc", "fact", "test")
for rel, marks, n in plan:
    counted = ", ".join(f"{marks.count(k)} {k}" for k in KINDS_OF_MARK if k in marks)
    print(f" {src.name if one_file else rel}: {n} lines, {len(marks)} places marked `{MARK} KIND:` ({counted or 'none'})")

if parts:
    tell_parts(parts)
follow(PAGES[kind], name, dst.relative_to(ROOT), name if kind == "components" else None)
