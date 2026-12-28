"""A new node's skeleton from its node type, roles and edge types (`scripts/new_node.py NAME --type TYPE`).

Everything a skeleton says of its type is read from the declarations of `crates/mr-parts/`: what every node
of the type takes and gives and its corner cases from its `node_type!`; how an input or output of an edge
type is stated from the nodes there are, as most of them state it, else the edge type's own `port`. An
edge type's name is its module's, as the contracts say it (`camera_data`, `field<Rgb>`), longer only where
two would be one."""
import collections
import difflib
import functools
import json
import pathlib
import re
import shutil
import subprocess

import layout

ROOT = pathlib.Path(__file__).resolve().parents[1]
PARTS = ROOT / "crates/mr-parts"
PATH = re.compile(r"(?<![\w:.\"$])[A-Za-z_]\w*(?:::[A-Za-z_]\w*)*")
MAKER = re.compile(r"\bfn (\w+)(?:<[^>]*>)?\(role: impl Role\) -> Port\b")
# An edge type of one held number, whose macro writes its trait, its `Value` and its `port`.
HELD = re.compile(r"\bheld::edge! \{")
MADE = re.compile(r"((?:\w+::)+(\w+))(::<[\w:]+>)?\((In|Out)::(\w+)\)")
SIDES = {"In": ("takes", "input"), "Out": ("gives", "output")}

Contract = collections.namedtuple("Contract", "name file text module takes in_roles gives out_roles cases")


class Refused(Exception):
    """What was asked for cannot be made: why."""


def camel(name):
    return "".join(w.capitalize() for w in name.split("_"))


def nearest(asked, names):
    return next(iter(difflib.get_close_matches(asked, sorted(names), 1, 0)), "none")


# ---- Reading Rust ----

def closing(text, at):
    """The index past the bracket closing the one at `at`, strings passed over."""
    depth, i = 0, at
    while i < len(text):
        if text[i] == '"':
            i = re.compile(r'"(?:\\.|[^"\\])*"', re.S).match(text, i).end()
            continue
        depth += (text[i] in "([{") - (text[i] in ")]}")
        i += 1
        if not depth:
            return i
    raise ValueError("a bracket never closed")


def split(text):
    """`text` at its commas outside brackets and generics."""
    out, depth = [""], 0
    for c in text:
        depth += (c in "([{<") - (c in ")]}>")
        if c == "," and not depth:
            out.append("")
        else:
            out[-1] += c
    return [s.strip() for s in out if s.strip()]


def leaves(tree, at=""):
    """The names a `use` brings in and the path of each."""
    tree = tree.strip()
    if tree.endswith("}"):
        head, inner = tree[:-1].split("{", 1)
        for part in split(inner):
            yield from leaves(part, at + head.strip())
        return
    path, _, name = (at + tree).partition(" as ")
    path = path.removesuffix("::self")
    yield (name or path.rsplit("::", 1)[-1]).strip(), path


class Source:
    """A Rust file of the library: its text without comments, its module's path, and what its names mean."""

    def __init__(self, file):
        self.file = file
        self.text = re.sub(r"^\s*//.*\n", "", file.read_text(), flags=re.M)
        parts = file.relative_to(PARTS).with_suffix("").parts
        self.module = "::".join(["crate", *(parts[:-1] if file.name in ("mod.rs", "contract.rs") else parts)])
        self.names = {}
        for tree in re.findall(r"^(?:pub(?:\(\w+\))? )?use ([^;]+);", self.text, re.M):
            self.names.update({n: self.rooted(p) for n, p in leaves(tree)})
        self.own = set(re.findall(r"\b(?:const|fn|mod|struct|enum|type|static|trait) (\w+)", self.text))

    def rooted(self, path):
        at = self.module
        if path.startswith("self::"):
            return f"{at}::{path[6:]}"
        while path.startswith("super::"):
            at, path = at.rsplit("::", 1)[0], path[7:]
            if not path.startswith("super::"):
                return f"{at}::{path}"
        return path

    def whole(self, code):
        """`code` of this file with every path in it from the crate's root, its roles as they are."""
        def one(m):
            first, _, rest = m[0].partition("::")
            if first in ("In", "Out"):
                return m[0]
            if first in self.names:
                return "::".join(filter(None, [self.names[first], rest]))
            return f"{self.module}::{m[0]}" if first in self.own else self.rooted(m[0])
        # Not within strings.
        return re.sub(r'"(?:\\.|[^"\\])*"|' + PATH.pattern, lambda m: m[0] if m[0][0] == '"' else one(m), code)


@functools.cache
def sources():
    """The files of the node types, nodes and edge types; no tests, and no generators, which state what
    the checks feed and not what a node takes."""
    files = [f for d in ("nodes", "edges") for f in sorted((PARTS / d).rglob("*.rs"))]
    return [Source(f) for f in files if "generators" not in f.parts and "tests" not in (*f.parts, f.stem)]


def sections(text):
    """The sections `NAME { .. }` of a `node_type!` in `text`, in order: (name, where its inside begins and ends)."""
    start = text.index("{", text.index("mr_core::node_type! "))
    end, at, out = closing(text, start), start + 1, []
    # Past the type's sentence.
    at = re.compile(r'\s*\w+: "(?:\\.|[^"\\])*";', re.S).match(text, at).end()
    while m := re.compile(r"\s*(\w+) \{").match(text, at, end):
        at = closing(text, m.end() - 1)
        out.append((m[1], m.end(), at - 1))
    return out


@functools.cache
def contracts():
    """Every node type's contract, by its name."""
    out = {}
    for s in sources():
        if s.file.parent.parent != PARTS / "nodes" or s.file.name != "contract.rs" or "mr_core::node_type! " not in s.text:
            continue
        found = {"takes": {}, "gives": {}, "roles takes": {}, "roles gives": {}, "cases": []}
        side = None
        for name, a, b in sections(s.text):
            inside = split(s.text[a:b])
            side = name if name in ("takes", "gives") else side
            if name in ("takes", "gives", "roles"):
                found[f"roles {side}" if name == "roles" else name] = {r.strip(): s.whole(t.strip()) for r, t in (i.split(":", 1) for i in inside)}
            elif name == "cases":
                found["cases"] = [s.whole(i) for i in inside]
        name = s.file.parent.name
        out[name] = Contract(name, s.file, s.file.read_text(), s.module, found["takes"], found["roles takes"],
                             found["gives"], found["roles gives"], found["cases"])
    return out


def declaring(text, side, roles):
    """The `text` of a node type's file with `roles` (each `ROLE: TYPE`) beside those its nodes' own inputs
    (`side` In) or outputs (Out) may have, and the line of it saying so."""
    found = sections(text)
    k = next(k for k, s in enumerate(found) if s[0] == SIDES[side][0])
    if k + 1 < len(found) and found[k + 1][0] == "roles":
        _, a, b = found[k + 1]
        line = f"roles {{ {', '.join([*split(text[a:b]), *roles])} }}"
        return text[:text.rindex("roles", 0, a)] + line + text[b + 1:], line
    end = found[k][2] + 1
    line = f"roles {{ {', '.join(roles)} }}"
    return f"{text[:end]}\n    {line}{text[end:]}", line


# ---- The edge types and how a port of each is stated ----

@functools.cache
def edges():
    """The Rust type each edge type carries, by the edge type's name."""
    types = {t for c in contracts().values() for of in (c.takes, c.in_roles, c.gives, c.out_roles) for t in of.values()}
    types |= {f"{s.module}::Value" for s in sources() if HELD.search(s.text) or "port" in MAKER.findall(s.text) and "pub type Value = " in s.text}

    def forms(t):
        outer, _, element = t.rstrip(">").partition("<")
        outer, element = outer.split("::"), element.split("::")
        inner = ["::".join(element[-n:]) for n in range(1, len(element) + 1)]
        # By its module, then by module and type, and longer.
        for name in ["::".join(outer[-2:-1]), *("::".join(outer[-n:]) for n in range(2, len(outer) + 1))]:
            yield from (f"{name}<{e}>" if e else name for e in inner)
    said = collections.Counter(f for t in types for f in set(forms(t)))
    return {next(f for f in forms(t) if said[f] == 1): t for t in types}


def edge(asked):
    """The Rust type of the edge type `asked`."""
    if asked in edges():
        return edges()[asked]
    # An edge type of elements, of one no contract names: by its whole path.
    if m := re.fullmatch(r"(\w+)<(crate(?:::\w+)+)>", asked):
        for name, t in edges().items():
            if name.startswith(f"{m[1]}<"):
                return f"{t.split('<')[0]}<{m[2]}>"
    raise Refused(f"`{asked}`: no edge type; the nearest is `{nearest(asked, edges())}` (all: {', '.join(sorted(edges()))})")


@functools.cache
def makers():
    """Every function making a port of a role, by its path."""
    return {f"{s.module}::{n}" for s in sources() for n in MAKER.findall(s.text) + ["port"] * bool(HELD.search(s.text))}


def seen(code):
    """Whether a node may name every item `code` names by its path (one private to its module it may not)."""
    for path in re.findall(r"\bcrate(?:::\w+)+", code):
        module, _, item = path.rpartition("::")
        for s in sources():
            if s.module == module and (m := re.search(rf"^( *)(pub(?:\(crate\))? )?(?:const|static|fn) {item}\b", s.text, re.M)) and not m[2]:
                return False
    return True


@functools.cache
def stated():
    """How the nodes there are state their ports: (per type, side and role, per carried type and side), each a
    count of the statements: a maker's path and the calls after it, as (call, whether it names a role)."""
    by_role, by_edge = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
    for s in sources():
        for m in MADE.finditer(s.text):
            home = s.whole(m[1])
            of = s.names.get(m[4], f"{s.module}::{m[4]}").split("::")
            if home not in makers() or of[:2] != ["crate", "nodes"] or of[2] not in contracts():
                continue
            calls, at = [], m.end()
            while c := re.compile(r"\s*\.\w+\(").match(s.text, at):
                at = closing(s.text, c.end() - 1)
                call = s.whole(s.text[c.start():at].strip())
                bare = re.sub(r'"[^"]*"', "", call[call.index("("):])
                # One made of the function's own variables says nothing outside it.
                if "|" not in bare and not re.search(r"(?<![\w:.])[a-z_]\w*(?![\w:!])", bare) and seen(call):
                    calls.append((call, bool(re.search(r"\b(In|Out)::", bare))))
            said = (home + s.whole(m[3] or ""), tuple(calls))
            by_role[of[2], m[4], m[5]][said] += 1
            contract = contracts()[of[2]]
            if carried := ({**contract.takes, **contract.in_roles} if m[4] == "In" else {**contract.gives, **contract.out_roles}).get(m[5]):
                by_edge[carried, m[4]][said[0], tuple(c for c in calls if not c[1])] += 1
    return by_role, by_edge


def port(contract, side, role, carried, optional, has):
    """The statement of a node's port of `role` carrying `carried`: as most nodes of the type state it,
    else as most of any type state one of that edge type, else by the edge type's own `port`. `has`:
    the roles the node has, any other's naming left out."""
    by_role, by_edge = stated()
    among = by_edge[carried, side]
    outer, _, element = carried.rstrip(">").partition("<")
    own = f"{outer.rsplit('::', 1)[0]}::port"
    usual = {s[0] for s in among} | {own + (f"::<{element}>" if element else "")}
    found = collections.Counter({s: n for s, n in by_role[contract.name, side, role].items() if s[0] in usual}) if contract else None
    if found or among:
        maker, calls = (found or among).most_common(1)[0][0]
    elif own in makers():
        maker, calls = own + (f"::<{element}>" if element else ""), ()
    else:
        raise Refused(f"`{role}`: no function of `{outer.rsplit('::', 1)[0]}` makes a port of a role, and no node states one")
    calls = [c for c, _ in calls if all(r in has for r in re.findall(r"\b(?:In|Out)::\w+", c))]
    if optional and ".optional()" not in calls:
        calls.append(".optional()")
    return f"{maker}({side}::{role}){''.join(calls)}"


def closure(module):
    """The trait of the edge type of one closure whose module `module` is, all of it stated by `closure!` or `held::edge!`; else None."""
    texts = (s.text for s in sources() if s.module == module)
    return next((m[1] for t in texts for m in re.finditer(r"\b(?:closure|held::edge)! \{.*?\btrait (\w+)", t, re.S)), None)


def called(carried):
    """Whether a value of `carried` is open functions, which its readers call."""
    module, _, name = carried.split("<")[0].rpartition("::")
    if name == "Value" and closure(module):
        return True
    return any(s.module == module and re.search(rf"\bpub type {name} = [^;]*\bdyn ", s.text) for s in sources())


def asked(carried, optional):
    """How a function takes an input of `carried`: asked through its edge type's trait, by value, where it is called,
    else as its finished value."""
    module, _, name = carried.split("<")[0].rpartition("::")
    dyn = [m for s in sources() if s.module == module for m in re.findall(rf"\bcalled!\({name}, (\w+)\)", s.text)]
    dyn += [t for t in [closure(module)] if t and name == "Value"]
    one = f"impl {module}::{dyn[0]}" if dyn else f"&{carried}"
    return f"Option<{one}>" if optional else one


# ---- What is asked for ----

@functools.cache
def apis():
    """Every API, by its name whether it runs a node's own code (`DynInstance::call`), no text."""
    return {f.parent.name: bool(re.search(r"^\s*native: true,", f.read_text(), re.M)) for f in sorted((PARTS / "apis").glob("*/mod.rs"))}


def nodes_of(kind):
    """The nodes of the node type `kind`, and those of them that are its references."""
    of = {n: is_ for n, (ty, is_, _) in sorted(layout.nodes().items()) if ty == kind}
    return list(of), [n for n, is_ in of.items() if is_ == "reference"]


def asked_ports(given, side, contract, new):
    """The node's own ports asked for, `ROLE` each, whose edge type its node type states, or `ROLE:EDGE` of a new
    role: ([(role, carried type, optional)], the roles new to the type, each `ROLE: TYPE`)."""
    takes, what = SIDES[side]
    common, own = ((contract.takes, contract.in_roles) if side == "In" else (contract.gives, contract.out_roles)) if contract else ({}, {})
    out, more = [], []
    for g in given:
        m = re.fullmatch(r"([a-z][a-z0-9_]*)(?::([^?]+))?(\??)", g)
        if not m or (m[3] and side == "Out"):
            raise Refused(f"`{g}`: an {what} is `ROLE`, or `ROLE:EDGE` where the role is new" + (", `?` after it where the node does without" if side == "In" else ""))
        role, carried = m[1], edge(m[2]) if m[2] else own.get(m[1])
        if role in common:
            raise Refused(f"`{role}`: every node of `{contract.name}` {takes} it, and the skeleton has it from the type: leave it out")
        if role in [r for r, _, _ in out]:
            raise Refused(f"`{role}`: said twice")
        if role in own and carried != own[role]:
            raise Refused(f"`{role}`: of `{own[role]}` in every node of `{contract.name}`, not `{m[2]}`: leave the edge type out")
        if contract and role not in own:
            if not new:
                line = declaring(contract.text, side, [f"{role}: {carried or 'TYPE'}"])[1]
                known = f"the nearest is `{nearest(role, [*own, *common])}`" if own or common else "it has none"
                raise Refused(f"`{role}`: no {what}'s role of `{contract.name}`; {known}. Where it is a new one: `--new`, "
                              f"and after `{takes}` of {contract.file.relative_to(ROOT)} the line `{line}`")
            more.append(f"{role}: {carried}")
        if not carried:
            raise Refused(f"`{role}`: a new role says its edge type: `{role}:EDGE`")
        out.append((role, carried, bool(m[3])))
    return out, more


def shortened(text):
    """`text` with each path from the crate's root said by its module's name, and the lines bringing those in."""
    found = sorted(set(re.findall(r"\bcrate(?:::\w+)+", text)))
    module = lambda p: p.rsplit("::", 1)[0]
    ends = collections.Counter(m.rsplit("::", 1)[-1] for m in {module(p) for p in found})
    short = {p for p in found if module(p).count("::") and ends[module(p).rsplit("::", 1)[-1]] == 1 and "::parts::" not in p}
    text = re.sub(r"\bcrate(?:::\w+)+", lambda m: "::".join(m[0].split("::")[-2:]) if m[0] in short else m[0], text)
    return text, "".join(f"use {m};\n" for m in sorted({module(p) for p in short}))


def made(name, kind, takes=(), gives=(), reference=None, untested=False, languages=None, new=False):
    """The skeleton's files by their paths under `crates/mr-parts/`, and what else is to be done outside
    them, a line each ([(node type's file, side, roles)]). `languages`: its APIs, those running a node's own
    code where none is said. Raises [`Refused`]."""
    contract = contracts().get(kind)
    if not contract and not new:
        raise Refused(f"`{kind}`: no node type; the nearest is `{nearest(kind, contracts())}` (`--new`: one of its own)")
    languages = languages or [a for a, native in apis().items() if native]
    if wrong := [a for a in languages if a not in apis()]:
        raise Refused(f"`{wrong[0]}`: no API; the nearest is `{nearest(wrong[0], apis())}`")
    own_in, new_in = asked_ports(takes, "In", contract, new)
    own_out, new_out = asked_ports(gives, "Out", contract, new)
    if contract:
        references = nodes_of(kind)[1]
        if reference and reference not in references:
            raise Refused(f"`{reference}`: no reference of `{kind}`" + (f"; the nearest is `{nearest(reference, references)}`" if references else ", which has none"))
        if references and not reference and not untested:
            raise Refused(f"`{kind}` has references ({', '.join(references)}): `--reference` one of them, or `--untested`")
    elif reference or untested:
        raise Refused(f"`{kind}` is new: its first node is its reference, compared with none")
    elif not own_out:
        raise Refused(f"`{kind}` is new: `--gives` what every node of it gives")
    inputs = [*((r, t, False) for r, t in (contract.takes if contract else {}).items()), *own_in]
    outputs = [*((r, t, False) for r, t in (contract.gives if contract else {}).items()), *own_out]
    has = {f"In::{r}" for r, _, _ in inputs} | {f"Out::{r}" for r, _, _ in outputs}
    ports = {side: [port(contract, side, *p, has) for p in all_] for side, all_ in (("In", inputs), ("Out", outputs))}

    mark = lambda what, said: f"// NEW({name}) {what}: {said}\n"
    head = lambda what, said: mark("doc", what) + f"//! TODO: {said}.\n"
    lines = lambda all_, ind: "".join(f"{ind}{l},\n" for l in all_)
    texts = [a for a in languages if not apis()[a]]
    native = next((a for a in [*languages, *apis()] if apis()[a]))
    known_too = not contract

    params = [f"{r}: {asked(t, o)}" for r, t, o in inputs]
    params = ", ".join(["&self", *params]) if len(params) < 4 else "\n" + lines(["&self", *params], " " * 8) + "    "
    body = "".join(mark("code", f"the code in {a} of its functions") + f'const {a.upper()}: &str = "";\n\n' for a in texts)
    body += mark("doc", "what the node keeps between runs and has from its knobs") + "pub struct NodeInstance;\n\n"
    body += "#[mr_macros::functions]\nimpl NodeInstance {\n"
    for r, t, _ in outputs:
        how = ("its own type in place of the `Arc`, implementing the edge type's trait" if called(t)
               else "one value per cell: `-> impl Fn([u32; 2]) -> E`, the output `.sized(..)`")
        given = f"std::sync::Arc<{t}>" if called(t) else t
        body += ("    " + mark("code", f"what it gives as `{r}`: the inputs it does not read left out; {how}")
                 + f"    #[function(gives = Out::{r})]\n    pub fn {r}({params}) -> {given} {{\n        todo!()\n    }}\n")
    body += "}\n\n"
    home = f"crate::nodes::{kind}"
    body += f'pub fn node() -> Node {{\n    NodeInstance::node("{native}", Node {{\n'
    fact = lambda said: "        " + mark("fact", said)
    if inputs:
        body += fact("its inputs as most nodes state them: what this one reads of each, and while which features")
        body += "        inputs: vec![\n" + lines(ports["In"], " " * 12) + "        ],\n"
    body += fact("its outputs as most nodes state them: what this one gives, and what of its inputs it hands on")
    body += "        outputs: vec![\n" + lines(ports["Out"], " " * 12) + "        ],\n"
    body += fact("its knobs, each with its default, range and meaning") + "        knobs: vec![],\n"
    if texts:
        body += f"        code: vec![{', '.join(f'({chr(34)}{a}{chr(34)}, {a.upper()})' for a in texts)}],\n"
    if not contract:
        body += '        known: mr_core::known_maker(known::answers),\n'
    if contract and contract.cases:
        body += "        cases: mr_core::Cases {\n            keeps: vec![\n"
        for c in contract.cases:
            body += "    " * 4 + mark("fact", f"its answer to `{'::'.join(c.split('::')[-2:])}`, by the name of one of the case's modes")
            body += f'                mr_core::Keeps {{ case: {c}.name, mode: "", ..Default::default() }},\n'
        body += "            ],\n            ..Default::default()\n        },\n"
    body += "        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))\n    })\n}\n"
    body, uses = shortened(body)
    roles = "::{In, Out}" if inputs else "::Out"
    core = ["Node", *(["InputRole"] if ".extent(" in body else [])]
    core = core[0] if len(core) == 1 else f"{{{', '.join(sorted(core))}}}"
    # Where it lies says what it is; a node of one file is that file.
    at = f"nodes/{kind}/references/{name}" if known_too else f"nodes/{kind}/{name}"
    says = {"does": f"// NEW({name}) doc: what it does, in one sentence."}
    says |= {} if known_too else {"reference": f"references/{reference}" if reference else None}
    # A new type's one procedure calls what every node must pass, as those of the other types do.
    like = None if contract else next(k for k in sorted(contracts()) if layout.procedure(k))
    procedure = layout.procedure(like or kind)
    says["procedure"] = f"../{procedure}" if known_too else procedure
    files = {f"{at}.json": json.dumps(says, indent=2) + "\n",
             f"{at}/mod.rs" if known_too else f"{at}.rs": head("the module doc below: how it does it, and what holds of it", "what this node does")
             + ("mod known;\n\n" if known_too else "") + uses + f"use {home}{roles};\nuse mr_core::{core};\n\n"
             + body.replace("{home}", home)}
    if known_too:
        def case(said, whole):
            given = [f"given::<{t}>(todo!())" if whole or not o else "None" for _, t, o in inputs]
            want = [f"Some(Expect::asked::<{t}>(|_| todo!()))" if called(t) else f"Some(Expect::stored::<{t}>(todo!()))" for _, t, _ in outputs]
            return ("        " + mark("test", "a case worked by hand: its name, a value per input, what is expected of each output")
                    + f'        Known {{\n            name: "{said}",\n            at: vec![],\n            runs: vec![KnownRun {{ inputs: vec![{", ".join(given)}], expect: vec![{", ".join(want)}] }}],\n        }},\n')
        answers, uses = shortened("pub fn answers() -> Vec<Known> {\n    vec![\n" + case("TODO: first", True) + case("TODO: second, of another outcome", False) + "    ]\n}\n")
        core = ["Expect", "Known", "KnownRun", *(["given"] if "given::" in answers else [])]
        files[f"{at}/known.rs"] = (head("the working of each answer below", "the known answers, worked by hand") + uses
                                                + f"use mr_core::known::{{{', '.join(core)}}};\n\n" + answers)
        declared = f"mr_core::node_type! {{\n    {camel(kind)}: \"TODO.\";\n    takes {{"
        fixed = [f"\n        {r}: {t}," for r, t, o in inputs if not o]
        declared += "".join(fixed) + ("\n    }\n" if fixed else "}\n")
        if loose := [f"{r}: {t}" for r, t, o in inputs if o]:
            declared += f"    roles {{ {', '.join(loose)} }}\n"
        declared += "    gives {" + "".join(f"\n        {r}: {t}," for r, t, _ in outputs) + "\n    }\n    cases {}\n    fields: &[MetaField::IS_COMPARED],\n}\n"
        declared, uses = shortened(declared)
        files |= {f"nodes/{kind}/{procedure}{end}": (PARTS / "nodes" / like / f"{procedure}{end}").read_text() for end in (".rs", ".json")}
        files[f"nodes/{kind}/contract.rs"] = (head("the module doc below: what its nodes share", "the job of this node type") + uses + "use mr_core::MetaField;\n\n"
                                         + mark("fact", "the job in one sentence, its corner cases, and what an output's data comes from (`of`)") + declared)
    return files, [(contract.file, side, r) for side, r in (("In", new_in), ("Out", new_out)) if r]


# ---- The self-check ----

def refusals():
    """What is asked for wrongly is refused, saying what is there: the problems found."""
    kind = next(k for k, c in contracts().items() if c.in_roles and nodes_of(k)[1])
    contract, reference = contracts()[kind], nodes_of(kind)[1][0]
    role, a_type = next(iter(contract.in_roles)), min(edges())
    other = next(e for e, t in edges().items() if t != contract.in_roles[role])
    api = min(apis())
    ok = dict(name="skeleton", kind=kind, reference=reference)
    cases = [
        ("a type misspelled", {**ok, "kind": f"{kind}x"}, f"nearest is `{kind}`"),
        ("a role misspelled", {**ok, "takes": [f"{role}x:{a_type}"]}, f"nearest is `{role}`"),
        ("the line a role lacks", {**ok, "takes": [f"{role}x:{a_type}"]}, f"{role}x: {edges()[a_type]} }}"),
        ("a role of another edge type", {**ok, "takes": [f"{role}:{other}"]}, "leave the edge type out"),
        ("a new role of no edge type", {**ok, "takes": [f"{role}x"], "new": True}, f"`{role}x:EDGE`"),
        ("an edge type misspelled", {**ok, "takes": [f"{role}:{a_type}x"]}, f"nearest is `{a_type}`"),
        ("a reference misspelled", {**ok, "reference": f"{reference}x"}, f"nearest is `{reference}`"),
        ("no word on its reference", {**ok, "reference": None}, reference),
        ("a role the contract fixes", {**ok, "takes": [f"{next(iter(contract.takes))}:{a_type}"]}, "leave it out"),
        ("an output done without", {**ok, "gives": [f"{role}:{a_type}?"]}, "ROLE:EDGE"),
        ("an API misspelled", {**ok, "languages": [f"{api}x"]}, f"nearest is `{api}`"),
        ("a new type giving nothing", dict(name="skeleton", kind="no_such_type", new=True), "--gives"),
    ]
    bad = []
    for what, asked, says in cases:
        try:
            made(**asked)
            bad.append(f"{what}: not refused")
        except Refused as r:
            bad += [f"{what}: {r}"] if says not in str(r) else []
    return bad


def all_made():
    """A skeleton of each node type, one input more in it that it does without, of a role new to the type, and
    one of a type there is not: {name: (files, what is to be declared)}."""
    # Of the edge types one of elements, stored, and one of open functions.
    elements = min(e for e, t in edges().items() if "<" in e and not called(t))
    functions = min(e for e, t in edges().items() if called(t))
    more = dict(takes=[f"of_a_skeleton:{functions}?"], languages=list(apis()), new=True)
    out = {}
    for kind in contracts():
        references = nodes_of(kind)[1]
        out[f"skeleton_{kind}"] = made(f"skeleton_{kind}", kind, reference=next(iter(references), None), untested=not references, **more)
    out["skeleton_new"] = made("skeleton_new", "skeleton_type", **{**more, "takes": [f"seen:{elements}", *more["takes"]]},
                               gives=[f"seen:{elements}", f"asked:{functions}"])
    return out


def unmarked(name, files):
    """The files of the skeleton `name` that could land as they are: a place left to fill with no mark above it."""
    bad = []
    for path, text in files.items():
        marked = False
        for line in text.splitlines():
            marked = marked or f"// NEW({name}) " in line
            if ("todo!()" in line or "TODO" in line) and not marked:
                bad.append(f"{path}: `{line.strip()}` before any mark")
        # A new type's procedure is whole as it is.
        bad += [] if marked or "/tests/" in path else [f"{path}: no mark"]
    return bad


def self_check():
    """Everything but the build: the problems found."""
    return refusals() + [b for n, (files, _) in all_made().items() for b in unmarked(n, files)]


def written(at, text):
    """Writes `text` (bytes) to `at` where it holds another, so that what is unchanged is not built again."""
    if not at.is_file() or at.read_bytes() != text:
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_bytes(text)


def build():
    """Every skeleton of [`all_made`] compiled, in one build of a copy of the library holding them all, the
    roles they lack declared as they say: the problems found."""
    top = ROOT / "target/skeletons"
    copy = top / "crates/mr-parts"
    files = {f.relative_to(PARTS): f.read_bytes() for f in PARTS.rglob("*") if f.is_file() and f.relative_to(PARTS).parts[0] != "tests"}
    lacking = {}
    for new, declare in all_made().values():
        files |= {pathlib.Path(p): t.encode() for p, t in new.items()}
        for file, side, roles in declare:
            lacking.setdefault(file.relative_to(PARTS), []).append((side, roles))
    for file, more in lacking.items():
        text = files[file].decode()
        for side, roles in more:
            text = declaring(text, side, roles)[0]
        files[file] = text.encode()
    # The library alone, without what its tests stand on, which stand on it.
    alone = re.sub(r"^\[(dev-dependencies|\[test\])\]\n(?:(?!\[).*\n?)*", "", files[pathlib.Path("Cargo.toml")].decode(), flags=re.M)
    files[pathlib.Path("Cargo.toml")] = alone.encode()
    for path, text in files.items():
        written(copy / path, text)
    for f in [f for f in copy.rglob("*") if f.is_file() and f.relative_to(copy) not in files]:
        f.unlink()
    for d in sorted((d for d in copy.rglob("*") if d.is_dir()), reverse=True):
        if not any(d.iterdir()):
            d.rmdir()
    # The workspace's own tables, of one member, its paths those of this checkout.
    tables = re.split(r"^(?=\[)", (ROOT / "Cargo.toml").read_text(), flags=re.M)
    keep = "".join(t for t in tables if re.match(r"\[(workspace|profile|patch)\b", t))
    keep = re.sub(r"^members = .*$", 'members = ["crates/mr-parts"]', keep, flags=re.M)
    keep = re.sub(r'path = "([^"]+)"', lambda m: f'path = "{(copy if m[1] == "crates/mr-parts" else ROOT / m[1]).as_posix()}"', keep)
    written(top / "Cargo.toml", keep.encode())
    # What it builds with is what the checkout does.
    if not (top / "Cargo.lock").is_file() or (top / "Cargo.lock").stat().st_mtime < (ROOT / "Cargo.lock").stat().st_mtime:
        shutil.copyfile(ROOT / "Cargo.lock", top / "Cargo.lock")
    # Its build script reads the core beside it.
    core = top / "crates/mr-core"
    if not core.exists():
        core.symlink_to(ROOT / "crates/mr-core", target_is_directory=True)
    r = subprocess.run(["cargo", "check", "-q", "--lib", "--message-format=short", "--target-dir", str(ROOT / "target")],
                       cwd=copy, capture_output=True, text=True)
    errors = [l for l in r.stderr.splitlines() if "error" in l]
    return (errors or [r.stderr[-2000:]]) if r.returncode else []
