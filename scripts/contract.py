#!/usr/bin/env python3
"""The contract of a kind of thing, printed: what one must keep, and what holds it to that.

  scripts/contract.py              the kinds, each with the type declaring one and its promises counted
  scripts/contract.py KIND...      each printed: what its type declares, then every promise: each
                                   section of the constitution cited, once, by number and title,
                                   with what it states (the first sentence of each of its points;
                                   `spec.py N` prints it whole), or the promise's own words; under
                                   it, for each promise, who keeps it and what holds it
  scripts/contract.py --unheld     the promises nothing holds, then the constitution's sections
                                   no promise cites
  scripts/contract.py --self-check every section cited is printed with what it states, once

Read as text from the tables (`crates/*/tests/contract.rs`), whose tests hold that they are true
(`check.py test contract`). It states nothing itself."""
import pathlib
import re
import sys

import spec

ROOT = spec.ROOT
TABLE = re.compile(r"^const [A-Z_]+: ThingKind = ThingKind \{\n(.*?)^\};", re.M | re.S)
STRING = r'"((?:[^"\\]|\\.)*)"'
PROMISE = re.compile(r"^        (rule|says)\(\s*" + STRING + r",\s*(\w+),\s*(\w+)", re.M | re.S)
KEEPS = {"Author": "whoever writes one", "Pipeline": "whoever writes a program", "Core": "the core"}
HOLDS = {
    "Type": "the compiler, by `{}`", "Build": "the build, which stops saying \"{}\"",
    "Test": "the test `{}`", "Procedure": "the test of each node, by the procedure `{}`", "Walk": "a walk over every one, in the table",
    "Review": "review alone", "Nothing": "NOTHING", "Untrue": "NOTHING: the code does not keep it",
}


def words(string):
    """A Rust string literal's text."""
    return re.sub(r"\\\n\s*", "", string).replace('\\"', '"')


def read(file):
    """The tables of `file`. One seeming to hold none is refused: every check of nothing passes."""
    found = TABLE.findall(file.read_text())
    if not found:
        sys.exit(f"contract: {file.relative_to(ROOT)}: no table is read out of it (their type renamed?)")
    return found


def kinds():
    """Every kind of the tables: (name, type, promises), a promise (rule, words, by, holder, how)."""
    found = []
    for table in sorted(ROOT.glob("crates/*/tests/contract.rs")):
        for body in read(table):
            field = {f: words(re.search(rf"^    {f}: " + STRING, body, re.M).group(1)) for f in ("name", "ty")}
            at = list(PROMISE.finditer(body))
            promises = []
            for m, end in zip(at, [m.start() for m in at[1:]] + [len(body)]):
                said, text, by, held = m.groups()
                rest = body[m.end():end]
                if held == "Refusal":
                    who, when = (re.search(p, rest).group(1) for p in (r'by: "([^"]*)"', r"when: (\w+)"))
                    how = f"the refusal of `{who}`, as it is {when.lower()}"
                else:
                    named = re.match(r"\(\s*" + STRING, rest)
                    how = HOLDS[held].format(words(named.group(1)) if named else "")
                promises.append((text if said == "rule" else "", "" if said == "rule" else words(text), by, held, how))
            # One the reading above misses would be unsaid: each stands at the start of a line.
            assert len(promises) == len(re.findall(r"\b(?:rule|says)\(\s*\"", body)), field["name"]
            found.append((field["name"], field["ty"], promises))
    return found


def holding(where, new=False):
    """The test files holding what whoever adds a thing under crates/mr-parts/`where` must keep:
    the tables' own, whose walks go over every thing, and those the table of the kind lying there
    names (its `dir`; a program is a file, not a directory). What the core keeps for the kind is
    held where the core changes. `new`: of a directory of it that new parts alone reach, whose
    generators, lying in it, are new too: their table's tests as well. What a procedure holds is held by
    the test of each node (`nodes`), but of new parts, each gated by itself, by theirs; of `references`,
    whose tests check many nodes, the tests promised alone (`references::TEST`)."""
    tables = ROOT / "crates/mr-parts/tests/contract.rs"
    found = {tables.stem}
    for body in read(tables):
        name = re.search(r'^    name: "([^"]*)"', body, re.M).group(1)
        if f'    dir: "{where}",' in body or where == "pipelines" and name == "pipeline" or new and where == "edges" and name == "generator":
            for m in PROMISE.finditer(body):
                if m.group(3) != "Core" and m.group(4) == "Test":
                    file, test = re.match(r'\("(\w+)::(\w+)"', body[m.end():]).groups()
                    found.add(f"{file}::{test}" if new and file == "references" else file)
                elif m.group(3) != "Core" and m.group(4) == "Procedure" and not new:
                    found.add("nodes")
    return found


def stated(text):
    """What the section `text` states: the first sentence of each of its points (of a row of the
    vocabulary, its meaning), without the marks of who decided it and when."""
    if text.startswith("|"):
        points = [text.rstrip("| ").split(" | ", 2)[-1]]
    else:
        # A point: a paragraph, or an item of a list at its top (what is indented belongs to it).
        points = re.split(r"\n(?=- )|\n\n(?=\S)", text.split("\n", 1)[-1].strip())
    out = []
    for point in points:
        whole = re.sub(r"\s+", " ", point.removeprefix("- ")).replace("**◇** ", "")
        whole = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", re.sub(r" \((?:[^()]*\b)?owner,[^()]*\)|^\((?:owner|derived),[^()]*\) ", "", whole))
        out.append(re.split(r"(?<=[.:])\s(?=[A-Z*`\"-])", whole, maxsplit=1)[0])
    return [p for p in out if p]


def printed(promises, text, sections):
    """The lines of `promises`, those citing one section together under its title (`text`) and what
    it states (`sections`), where the first of them stands."""
    out, done = [], set()
    for rule, says, by, _, how in promises:
        if rule in done:
            continue
        done |= {rule} - {""}
        alike = [p for p in promises if p[0] == rule] if rule else [(rule, says, by, _, how)]
        out.append(f"* {text.get(rule, rule) if rule else says}")
        out += [f"    {s}" for s in (stated(sections[rule][2]) if rule in sections else [])]
        out += [f"    - kept by {KEEPS[p[2]]}; held by {p[4]}" for p in alike]
    return out


def self_check():
    """Every section a kind cites is printed once, with what it states, and every promise under
    one; 0 when so."""
    text, sections, bad, cited = rules(), spec.by_number(), [], 0
    for name, _, promises in kinds():
        lines = printed(promises, text, sections)
        for rule in {p[0] for p in promises} - {""}:
            cited += 1
            at = [i for i, l in enumerate(lines) if l == f"* {text.get(rule, rule)}"]
            if len(at) != 1 or not re.match(r"    [^- ].{9}", lines[at[0] + 1]):
                bad.append(f"{name}: {rule} printed {len(at)} times, or without what it states")
        if sum(l.startswith("    - kept by ") for l in lines) != len(promises):
            bad.append(f"{name}: not every promise is printed")
    print(f"contract --self-check: {'ok' if not bad else 'FAILED'} ({cited} citations)", *bad, sep="\n  " if bad else "")
    return 1 if bad else 0


def rules():
    """The constitution's sections: number -> its number, title and file."""
    return {n: f"[{n}] {title} ({file})" for n, (file, title, _) in spec.by_number().items()}


def declared(path):
    """What the type at `path` declares, as its source says: its doc, then its members, each with
    the first sentence of its own."""
    crate, *_, last = path.split("::")
    holder = path.split("::")[-2]
    name, member = (holder, last) if holder[0].isupper() else (last, None)
    # Of several types of one name, that of the module the path names.
    files = sorted((ROOT / "crates" / crate.replace("_", "-") / "src").rglob("*.rs"))
    for file in sorted(files, key=lambda f: f.stem not in path.split("::")):
        lines = file.read_text().splitlines()
        for i, line in enumerate(lines):
            if not re.match(rf"\s*pub (struct|enum|trait|type|const|static) {name}\b", line):
                continue
            doc = lambda k: comment(lines, k)
            out = [f"{line.strip()} ({file.relative_to(ROOT)}:{i + 1})", *(f"  {d}" for d in doc(i))]
            end = next((k for k in range(i, len(lines)) if lines[k].startswith("}")), i)
            for k in range(i + 1, end):
                m = re.match(r"    (?:pub (?!fn)|fn )?(\w+)\s*[:({,]", lines[k])
                if m and (member in (None, m.group(1))) and not lines[k].startswith("    //"):
                    out.append(f"  - {lines[k].strip().rstrip(',{ ')}: {first(' '.join(doc(k)))}")
            return out
    return [path]


def comment(lines, k):
    """The doc comment above line `k`, attributes passed over."""
    out = []
    while k > 0 and re.match(r"\s*(///|#\[)", lines[k - 1]):
        k -= 1
        if "///" in lines[k]:
            out.insert(0, lines[k].split("///", 1)[1].strip())
    return out


def first(text):
    """The first sentence of `text`."""
    return re.split(r"(?<=\.)\s", text, maxsplit=1)[0]


def main():
    args, all_kinds, text = sys.argv[1:], kinds(), rules()
    if args == ["--self-check"]:
        return self_check()
    if args == ["--unheld"]:
        cited = set()
        for name, _, promises in all_kinds:
            for rule, says, _, held, how in promises:
                cited.add(rule)
                if held in ("Nothing", "Untrue"):
                    print(f"{name}: {text[rule] if rule else says}: {how}")
        free = [r for r in text if r not in cited]
        for r in free:
            print(text[r])
        print(f"contract: {len(free)} of {len(text)} sections cited by no promise")
        return 0
    if not args:
        for name, ty, promises in all_kinds:
            loose = sum(p[3] in ("Nothing", "Untrue") for p in promises)
            print(f"{name:20} {ty:40} promises: {len(promises)}, held by nothing: {loose}")
        return 0
    for a in args:
        found = [k for k in all_kinds if k[0] == a]
        if not found:
            print(f"no kind `{a}` (the kinds: {', '.join(k[0] for k in all_kinds)})")
            return 1
        name, ty, promises = found[0]
        print(f"# {name}\n")
        print("\n".join(declared(ty)) + "\n")
        print("\n".join(printed(promises, text, spec.by_number())) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
