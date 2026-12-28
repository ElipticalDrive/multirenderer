#!/usr/bin/env python3
"""A new part to be written in place: a node's skeleton from its type, roles and edge types, or a copy of
an existing part (a node, a node type, a world or a program) to rewrite.

  scripts/new_node.py NAME --type TYPE [--takes ROLE[:EDGE][?] ..] [--gives ROLE[:EDGE] ..]
                           [--reference NODE | --untested] [--apis scalar,wgsl] [--new] [--dry-run]
  scripts/new_node.py NAME --like PATTERN [--dry-run]       a node
  scripts/new_node.py NAME --like KIND/PATTERN [--dry-run]  KIND: nodes (a node type), worlds or pipelines
  scripts/new_node.py --self-check [build]                  see below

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

`--self-check`: each node gives a copy code to rewrite or is refused, what is asked for wrongly of
`--type` is refused, and a skeleton of each node type, and of a type there is not, is marked. `build`: these
skeletons compile, all in one build of a copy of the library under target/skeletons.

`--like` copies the node PATTERN, its code and the JSON beside it, into the directory of its node type, renames
PATTERN's name in it (the word `PATTERN` and its CamelCase form, as the binding rule reads
names), and marks with a comment every place holding PATTERN's own algorithm or statement,
left in place so the copy builds and passes PATTERN's checks until rewritten, each mark saying
its kind (a node that is but a call of the declaration a generator of its type shares with it is copied
from there, where its code is; where that cannot be taken apart from the generator, the script
refuses and names the nodes of the node type that can be copied): `// NEW(NAME) code:` a code place (every function body, text code `const ...: &str`),
`// NEW(NAME) doc:` a statement in words (the module doc, the node's doc), `// NEW(NAME)
fact:` a fact of the node (`node()`, cases, regions), `// NEW(NAME) test:` a unit
test. A generator's or a probe's copy is one too; of a reference, what makes it one stays behind, its known
answers and its place (the copy is a technique compared with it). Then prints the steps that follow, read from the procedure's own page
(docs/architecture/procedures/), and of a node the parts each port of the node type gives or reads in
the type's other techniques (a technique giving fewer than the others cannot stand in their
place in a pipeline whose readers read them), by the test `the_parts_of_its_type` of
tests/node.rs (a build of that test where it is not built yet). No file but the
copy's own is written. Of a node type its declaration is copied, and the code its nodes share, not its nodes. Of the other kinds the copy is renamed and marked alike; an edge type or an API is written by hand, as its page says. A mark left standing fails `binding` and
`check.py changed`. `--dry-run`: prints the plan, writes nothing."""
import argparse
import json
import os
import pathlib
import re
import subprocess
import sys

import layout
import skeleton

ROOT = pathlib.Path(__file__).resolve().parents[1]
PARTS = ROOT / "crates/mr-parts"
KINDS = ("nodes", "edges", "apis", "worlds")
# What is copied, by its procedure.
PAGES = {"node": "add-node", "nodes": "add-node-type", "worlds": "add-world", "pipelines": "add-pipeline"}

# What a generator of a node type shares with a node of it: the node is a call of the declaration, and so is
# the generator, below it.
CALL = re.compile(r"pub fn node\(\) -> (?:mr_core::)?Node \{\n    crate::nodes::([\w:]+)::(\w+)\(\)\n\}\n")
DOC = r"(?:///.*\n)*"
# What declares a node: its function, or the macro writing it for a node holding one number.
DECLARES = re.compile(r"pub fn node\(\)|\bheld::node! \{")
GENERATOR = re.compile(DOC + r"pub fn node\(\) -> Node \{\n    (\w+)\(\)\n\}\n")


def code(node):
    """The file holding the code of `node`."""
    return layout.code(layout.nodes()[node][2])


def declared(node):
    """Where the code of `node` is: (its file, the function there declaring it: None where it
    is the node's own `node()`); None where it is a call of what cannot be copied as it is."""
    own = code(node)
    call = CALL.search(own.read_text())
    if not call:
        return own, None
    there = layout.code("nodes/" + call[1].replace("::", "/"))
    text = there.read_text() if there.is_file() else ""
    made = GENERATOR.search(text)
    return (there, call[2]) if made and made[1] == call[2] and f"\npub fn {call[2]}() -> Node {{\n" in text else None


def alone(text, function):
    """The `text` of a declaration by `function` shared with a generator, as a node's own: the
    generator away, and what declares it named as a node's is."""
    text = GENERATOR.sub("", text)
    return re.sub(rf"^{DOC}pub fn {function}\(\) -> Node", "pub fn node() -> Node", text, flags=re.M).rstrip("\n") + "\n"


def camel(n):
    return "".join(w.capitalize() for w in n.split("_"))


def technique(text):
    """The `text` of a reference as a technique's compared with it: without its known answers."""
    if m := re.search(r"known_maker\((\w+)\),\n", text):
        # Answers of the file's own.
        text = re.sub(rf"^{DOC}fn {m[1]}\(\).*?^\}}\n\n|^use mr_core::known::.*?;\n", "", text, flags=re.M | re.S)
    return re.sub(r"^mod known;\n+|^ *known: mr_core::known_maker\(.*\),\n", "", text, flags=re.M)


def tested(text):
    """The unit tests `text` of a reference as those of a technique copied from it: without each that calls its
    known answers, which stay behind; empty where none is left."""
    known = r"(?<!::)\bknown::|\bsuper::known::"
    left = re.sub(rf"^{DOC}#\[test\]\nfn .*?^\}}\n\n?", lambda m: "" if re.search(known, m[0]) else m[0], text, flags=re.M | re.S)
    return left.rstrip("\n") + "\n" if "#[test]" in left else ""


def said(pattern, name):
    """The JSON of `name`, a copy of the node `pattern`: (its path without the ending, its text)."""
    ty, is_, at = layout.nodes()[pattern]
    says = json.loads((PARTS / f"{at}.json").read_text())
    says["does"] = f"// NEW({name}) doc: what it does, in one sentence: {says['does']}"
    if is_ == "reference":
        # What a reference states of its job is its type's to say, not a technique's.
        says = {k: v for k, v in says.items() if k != "job"} | {"reference": f"references/{pattern}"}
        at = f"nodes/{ty}/{pattern}"
        says["procedure"] = says["procedure"].removeprefix("../")
    # No list has it yet; one that is in none says why itself.
    says.pop("unlisted", None)
    return f"{at.rsplit('/', 1)[0]}/{name}", json.dumps(says, indent=2, ensure_ascii=False) + "\n"


def self_check():
    """Each node gives a copy its own code: no call of a declaration elsewhere, one declaration, no
    generator's; or is refused. 0 when all do."""
    bad, refused = [], []
    names = layout.nodes()
    for n, (_, is_, _) in names.items():
        if (found := declared(n)) is None:
            refused.append(n)
            continue
        text = found[0].read_text()
        text = alone(text, found[1]) if found[1] else text
        made = technique(text) if is_ == "reference" else text
        if CALL.search(made) or len(DECLARES.findall(made)) != 1 or is_ == "reference" and "known_maker" in made:
            bad.append(n)
        # A reference's copy names it, and is one no more.
        at, says = said(n, "copied")
        if is_ == "reference" and ("/references/" in at or json.loads(says)["reference"] != f"references/{n}"):
            bad.append(n)
    print(f"new_node --self-check: {'ok' if not bad else 'FAILED: ' + ', '.join(bad)} "
          f"({len(names)} nodes, refused: {', '.join(refused) or 'none'})")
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
    """The parts each port of the node type of the node `pattern` gives or reads in the type's techniques, as
    tests/node.rs `the_parts_of_its_type` prints them; or why not."""
    env = {**os.environ, "MR_CHECK_NODE": pattern}
    r = subprocess.run(["cargo", "test", "-q", "--workspace", "--profile", "verify", "--test", "parts_tests", "--",
                        "--ignored", "--exact", "--nocapture", "node::the_parts_of_its_type"],
                       cwd=ROOT, env=env, capture_output=True, text=True)
    lines = [l for l in r.stdout.splitlines() if l.startswith("parts: ")]
    if r.returncode != 0 or not lines:
        return f"(not found: `cargo test --test parts_tests node::the_parts_of_its_type` failed; {(r.stdout + r.stderr)[-300:]})"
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
    if taken := [f"{k}/" for k in KINDS if (PARTS / k / name).exists()] + [f"{n[2]}.json" for n in [layout.nodes().get(name)] if n] + ["pipelines/"] * (PARTS / "pipelines" / f"{name}.rs").exists():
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
    where = " ".join(str((PARTS / p).relative_to(ROOT)) for p in files)
    follow("add-node" if there else "add-node-type", a.name, where, a.name if there else None)


if sys.argv[1:] == ["--self-check"]:
    bad = skeleton.self_check()
    print(f"new_node --type --self-check: {'ok' if not bad else 'FAILED: ' + '; '.join(bad)} ({len(skeleton.contracts())} node types)")
    sys.exit(self_check() or bool(bad))
if sys.argv[1:] == ["--self-check", "build"]:
    bad = skeleton.build()
    print("new_node --self-check build: " + ("ok" if not bad else "FAILED:\n" + "\n".join(bad[:20])))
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
asked.usage = "scripts/new_node.py NAME --type TYPE .. | NAME --like PATTERN (--help: all of it)"
args = asked.parse_args()
name, pattern, dry = args.name, args.like, args.dry_run
free(name)
if args.type:
    sys.exit(from_type(args))
if args.takes or args.gives or args.reference or args.untested or args.new or args.apis:
    sys.exit("`--like` copies what PATTERN states: `--takes`, `--gives`, `--reference`, `--untested`, `--apis` and `--new` go with `--type`")
kind, _, pattern = pattern.rpartition("/")
kind = kind or "node"
if kind not in PAGES:
    sys.exit(f"`{kind}`: copied are {', '.join(k for k in PAGES if k != 'node')}, or a node by its name alone; the others: docs/architecture/procedures/README.md")
says, function, reference = None, None, False
if kind == "node":
    if pattern not in layout.nodes():
        sys.exit(f"`{pattern}`: no node; the nearest is `{skeleton.nearest(pattern, layout.nodes())}`")
    ty, is_, _ = layout.nodes()[pattern]
    if (found := declared(pattern)) is None:
        alike = [n for n, (t, _, _) in layout.nodes().items() if n != pattern and t == ty and declared(n)]
        sys.exit(f"`{pattern}`: its code is one with a generator's of its type, so there is nothing "
                 f"to copy and rewrite; of its node type `{ty}` can be copied: {', '.join(alike) or 'none'}")
    main, function = found
    reference = is_ == "reference"
    at, says = said(pattern, name)
    # A node of one file is that file; of more, their directory.
    one_file = main.name != "mod.rs"
    src, dst = main if one_file else main.parent, PARTS / (f"{at}.rs" if one_file else at)
else:
    one_file = kind == "pipelines"
    src = PARTS / kind / (f"{pattern}.rs" if one_file else pattern)
    main = src if one_file else src / ("contract.rs" if kind == "nodes" else "mod.rs")
    if not main.is_file():
        sys.exit(f"`{pattern}`: no {main.relative_to(ROOT)}")
    dst = PARTS / kind / (f"{name}.rs" if one_file else name)


def named(text):
    if function:
        # Its type names are the generator's too, not the node's.
        return re.sub(rf"\b({re.escape(pattern)}|{re.escape(src.stem)})\b", name, text)
    text = re.sub(rf"(?<![\w]){re.escape(pattern)}(?![\w])", name, text)
    return re.sub(rf"(?<![\w]){re.escape(camel(pattern))}(?=[A-Z_]|\b)", camel(name), text)


MARK = f"// NEW({name})"


def marked(text, in_test=False):
    """`text` with a mark before each place holding the pattern's own algorithm or statement; `in_test`: a file
    of unit tests."""
    out, marks = [], []
    lines = text.splitlines(keepends=True)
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
        elif re.match(r"(pub(\(crate\))? )?fn node\(\)", t):
            what = "fact", "the node's ports, knobs, functions and facts: state this technique's (cases, regions, knobs, apis)"
        elif re.match(r"(pub fn world\(\)|mr_core::node_type! )", t):
            what = "fact", "what it declares: state its own"
        elif re.match(r"(pub(\(crate\))? )?(const )?fn \w+", t) and not in_test:
            what = "code", "the pattern's code: rewrite, or keep where it is the same"
        elif t.startswith("cases:") or t.startswith("regions:"):
            what = "fact", "a fact of the pattern: true of this technique?"
        elif t.startswith("fn it_") or (in_test and re.match(r"fn \w+\(\)", t)):
            what = "test", "a unit test of the pattern: keep its form, compare with the reference (crate::same_bits)"
        if what:
            out.append(f"{ind}{MARK} {what[0]}: {what[1]}\n")
            marks.append(what[0])
        out.append(line)
    return "".join(out), marks



parts = ports(pattern) if kind == "node" else ""
files = [src] if one_file else sorted(p for p in src.rglob("*") if p.is_file() and not (reference and p.name == "known.rs"))
if kind == "nodes":
    # What declares the type and what its nodes share, not its nodes.
    files = [p for p in files if p.parent == src and p.suffix == ".rs" and not p.with_suffix(".json").is_file()]
    # Its procedures, and the unit tests of what is copied.
    files += [p for p in sorted((src / "tests").iterdir()) if p.with_suffix(".json").is_file() or src / p.name in files]
# A node's unit tests lie in its type's `tests/`, by its name.
own = PARTS / "nodes" / main.relative_to(PARTS / "nodes").parts[0] / "tests" / f"{(main.parent if main.name == 'mod.rs' else main).stem}.rs" if kind == "node" else None
if own and own.is_file() and (not reference or tested(own.read_text())):
    files = [*files, own]
plan = []
for f in files:
    rel = f.with_name(f"{name}.rs") if f == own else f.relative_to(src)
    text = f.read_text()
    text = alone(text, function) if function and f == main else text
    text = tested(text) if reference and f == own else text
    new = named(technique(text) if reference else text)
    if own and own not in files:
        # None of its unit tests is left.
        new = re.sub(r'^#\[cfg\(test\)\]\n#\[path = "[^"]*tests/\w+\.rs"\]\nmod tests;\n\n?', "", new, flags=re.M)
    if own:
        # The way to them from where the copy lies.
        to = dst if one_file else dst / rel
        up = "../" * (len(to.relative_to(PARTS / "nodes").parts) - 2) if f != own else ""
        new = re.sub(r'^(#\[path = ")(?:\.\./)*(tests/)', lambda m: m[1] + up + m[2], new, flags=re.M)
    # A procedure is whole as it is.
    if f.suffix == ".rs" and not (f.parent.name == "tests" and f.with_suffix(".json").is_file()):
        new, marks = marked(new, f.parent.name == "tests")
        plan.append((rel, marks, text.count("\n")))
    if not dry:
        to = rel if f == own else dst if one_file else dst / rel
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_text(new)
if says and not dry:
    dst.with_name(f"{name}.json").write_text(says)

print(f"{'would make' if dry else 'made'} {dst.relative_to(ROOT)} from {src.relative_to(ROOT)} ({len(files)} files)")
KINDS_OF_MARK = ("code", "doc", "fact", "test")
for rel, marks, n in plan:
    counted = ", ".join(f"{marks.count(k)} {k}" for k in KINDS_OF_MARK if k in marks)
    print(f" {rel.relative_to(PARTS) if rel.is_absolute() else src.name if one_file else rel}: {n} lines, {len(marks)} places marked `{MARK} KIND:` ({counted or 'none'})")

if parts:
    tell_parts(parts)
follow(PAGES[kind], name, dst.relative_to(ROOT), name if kind == "node" else None)
