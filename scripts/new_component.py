#!/usr/bin/env python3
"""A new part made from an existing one, to be rewritten in place: a component, or a node type, a
world or a program.

  scripts/new_component.py NAME --like PATTERN [--dry-run]       a component
  scripts/new_component.py NAME --like KIND/PATTERN [--dry-run]  KIND: nodes, worlds or programs
  scripts/new_component.py --self-check                          each component gives code to rewrite, or is refused

Copies `crates/mr-parts/components/PATTERN/` to `crates/mr-parts/components/NAME/`, renames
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
import os
import pathlib
import re
import subprocess
import sys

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


if sys.argv[1:] == ["--self-check"]:
    sys.exit(self_check())
args = sys.argv[1:]
if {"-h", "--help"} & set(args) or len(args) not in (3, 4) or args[1] != "--like" or args[3:] not in ([], ["--dry-run"]):
    sys.exit(__doc__)
name, pattern, dry = args[0], args[2], "--dry-run" in args
if not re.fullmatch(r"[a-z][a-z0-9_]*", name):
    sys.exit(f"`{name}`: a name is lower snake case (it becomes a module)")
kind, _, pattern = pattern.rpartition("/")
kind = kind or "components"
if kind not in PAGES:
    sys.exit(f"`{kind}`: copied are {', '.join(PAGES)}; the others: docs/architecture/procedures/README.md")
one_file = kind == "programs"
src = PARTS / kind / (f"{pattern}.rs" if one_file else pattern)
if not (src if one_file else src / "mod.rs").is_file():
    sys.exit(f"`{pattern}`: no {src.relative_to(ROOT)}")
# A name another part has, or a word code elsewhere says as a name, breaks the binding rule.
if taken := [k for k in KINDS if (PARTS / k / name).exists()] + ["programs"] * (PARTS / "programs" / f"{name}.rs").exists():
    sys.exit(f"`{name}`: already a part ({', '.join(taken)})")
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



def ports():
    """The parts each port of PATTERN's node type gives or reads in the type's techniques, as
    tests/component.rs `the_parts_of_its_type` prints them; or why not."""
    env = {**os.environ, "MR_CHECK_COMPONENT": pattern}
    r = subprocess.run(["cargo", "test", "-q", "--workspace", "--profile", "verify", "--test", "parts_tests", "--",
                        "--ignored", "--exact", "--nocapture", "component::the_parts_of_its_type"],
                       cwd=ROOT, env=env, capture_output=True, text=True)
    lines = [l for l in r.stdout.splitlines() if l.startswith("parts: ")]
    if r.returncode != 0 or not lines:
        return f"(not found: `cargo test --test parts_tests component::the_parts_of_its_type` failed; {(r.stdout + r.stderr)[-300:]})"
    return "\n".join(" " + l.removeprefix("parts: ") for l in lines)



parts = ports() if kind == "components" else ""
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


def steps(page):
    """The steps of the procedure `page` after the first, which this script is, and what ends it."""
    text = (ROOT / f"docs/architecture/procedures/{page}.md").read_text()
    said = text[text.index("\n2. ") + 1:text.index("**Never.**")].rstrip()
    said = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", said)
    return said.replace("NAME", name) if kind == "components" else said


if parts:
    print(f"""
The parts of its node type's ports, per technique of the type (`gives`, `carries` an input's
parts; `reads` on inputs): a technique giving fewer parts than the others cannot stand in
their place where a reader reads them (a hit without orientation where shading reads it):
{parts}""")
print(f"""
The steps that follow (docs/architecture/procedures/{PAGES[kind]}.md; the marks: grep -rn 'NEW({name})' {dst.relative_to(ROOT)}):

{steps(PAGES[kind])}""")
