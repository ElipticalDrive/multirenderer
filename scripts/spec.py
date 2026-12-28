#!/usr/bin/env python3
"""The constitution (docs/architecture/, the one source): its sections by number, and its lint.

  scripts/spec.py            check; prints problems and one line of totals; exit 1 on a problem
  scripts/spec.py N...       print those sections (`spec.py G17 Q7`)

A section is a heading that begins with its numbers (`### G17 Title`, `### G12, G13 Title`,
`### C4–C10 Title`: a range holds every number in it) down to the next heading, or a row of the
vocabulary's tables (`| **Term** | O5 | meaning |`). A number is one or two capitals and at most
three digits.
Checked: a number heads one section only; every number cited anywhere in the tree (`[G17]` in
text, `rule("G17", ..)` in a contract table) heads a section; every file of the directory stands
in the README's index with the numbers it holds, and the index names no other; no word the
vocabulary retires stands in any tracked file (vendor/ apart), alone or in a name, outside its row
there and the uses ALLOWED lists with their reasons. Of the procedures (`procedures/`): each stands in their README's index and has the parts of PARTS in that order, a
link of theirs leads to a file, and a cost named is a column of `cost.py`."""
import pathlib
import re
import subprocess
import sys

import cost

ROOT = pathlib.Path(__file__).resolve().parents[1]
DOC = ROOT / "docs/architecture"
ID = r"[A-Z]{1,2}\d{1,3}"
HEADING = re.compile(rf"#+ ({ID}(?:(?:, |–){ID})*) (.+)")
ROW = re.compile(rf"\| \*\*([^|*]+)\*\* \| ({ID}(?:, {ID})*) \| .*\|")
INDEXED = re.compile(r"\| \[[^\]]+\]\(([\w-]+\.md)\) \|.*\|([^|\n]*)\|")
CITED = re.compile(rf"\[({ID}[a-z]?)\](?!\()|\brule\(\s*\"({ID}[a-z]?)\"")
RETIRED = "## Retired words"
PARTS = ("**When.**", "**Steps.**", "**Ends when**", "**Never.**", "**Cost.**")  # of a procedure
# Where a retired word may stand: (files, the word with its surroundings, why it is not the retired
# one).
ALLOWED = [
    ('^scripts/spec\\.py$', '.*', 'this list and what it holds name the words'),
    ('^(crates/mr-(editor|yardsticks)/|src/|docs/editor/|docs/overview/editor-tour|crates/mr-parts/(src/paced|tests/speed)\\.rs|crates/mr-core/src/(speed|requested)\\.rs)', '(?i)\\w*frames?\\w*', 'one image shown on a display, as displays, egui and their speeds are spoken of'),
    ('^crates/mr-parts/tests/boundary\\.rs$', 'frames? presented', 'what the binary prints of those it shows'),
    ('^docs/overview/', 'edges-(one|sixteen)-frames?|per frame; the last frame', "a picture's file, and what the binary prints of those it shows"),
    ('^crates/mr-parts/edges/the_world/', "next_frame|celestial pole's frame", "the PNG crate's function; a frame of reference"),
    ('^(\\.github/|install\\.py|scripts/(?:check|ends)\\.py|crates/mr-core/src/speed\\.rs)', 'kernel(32)?', "the operating system's"),
    ('.', '(?i)\\b(data|acceleration)[ _-]?structures?|\\w*(acceleration_structure|AccelerationStructure)\\w*', "what an algorithm keeps its data in; the GPU APIs' name for theirs"),
    ('^crates/mr-parts/(apis/wgsl/|edges/ray_query/)', '\\bstructures?\\b', "acceleration structures, in the API's own code"),
    ('^crates/mr-parts/apis/wgsl/fold\\.rs$', '\\bcomponents\\b', "a field of the shader compiler's"),
    ('^crates/mr-parts/tests/binding\\.rs$', '\\bpath::Component\\b', 'a piece of a path, in the standard library'),
    ('^crates/(mr-parts/(build/code|tests/binding)|mr-testing/src/contract)\\.rs$', '\\.components\\(\\)', 'the pieces of a path, in the standard library'),
    ('^(rust-toolchain\\.toml|\\.github/workflows/check\\.yml)$', '\\bcomponents\\b', "rustup's, of a toolchain"),
    ('^install\\.py$', '\\bVisualStudio\\.Component\\b', "Visual Studio's, of what its installer installs"),
]
TEXT = (".md", ".rs", ".py", ".wgsl", ".toml", ".yml", ".txt", ".tour")


def numbers(listed):
    """The numbers a heading, a row or a cell of the index lists: `G12, G13`, `C4–C10`."""
    found = []
    for part in filter(None, (p.strip() for p in listed.split(","))):
        first, _, last = part.partition("–")
        letter, low = re.fullmatch(r"([A-Z]+)(\d+)", first).groups()
        high = re.fullmatch(r"([A-Z]+)(\d+)", last).group(2) if last else low
        found += [f"{letter}{n}" for n in range(int(low), int(high) + 1)]
    return found


def sections():
    """Every section: (its numbers, its file's name, its title, its text, its line)."""
    found = []
    for file in sorted(DOC.glob("*.md")):
        lines = file.read_text().splitlines()
        for i, line in enumerate(lines):
            if m := HEADING.fullmatch(line):
                end = next((k for k in range(i + 1, len(lines)) if lines[k].startswith("#")), len(lines))
                found.append((numbers(m.group(1)), file.name, m.group(2), "\n".join(lines[i:end]).rstrip(), i + 1))
            elif m := ROW.fullmatch(line):
                found.append((numbers(m.group(2)), file.name, m.group(1), line, i + 1))
    return found


def by_number():
    """Number -> (file, title, text), of the sections; of a number heading two, the first."""
    found = {}
    for held, file, title, text, _ in sections():
        for n in held:
            found.setdefault(n, (file, title, text))
    return found


def retired():
    """The words the vocabulary retires, and the lines of its file that may hold them."""
    lines = (DOC / "vocabulary.md").read_text().splitlines()
    start = next((i for i, l in enumerate(lines) if l == RETIRED), len(lines))
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("#")), len(lines))
    rows = {i + 1: m.group(1) for i in range(start, end) if (m := re.match(r"\| \*\*([^|*]+)\*\* \|", lines[i]))}
    return sorted(set(rows.values())), set(rows)


def tracked():
    """The tree's own text files, vendored code apart."""
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    return [ROOT / f for f in out.split("\0") if f.endswith(TEXT) and not f.startswith("vendor/") and (ROOT / f).is_file()]


def procedures():
    """What is wrong with the pages of `procedures/`, their index among them."""
    pages, problems = DOC / "procedures", []
    listed = set(re.findall(r"^\| \[[^\]]+\]\(([\w-]+\.md)\) \|", (pages / "README.md").read_text(), re.M))
    there = {p.name for p in pages.glob("*.md")} - {"README.md"}
    problems += [f"procedures/README.md: {f} is in the index or the directory, not in both" for f in sorted(listed ^ there)]
    for page in sorted(pages.glob("*.md")):
        text, name = page.read_text(), f"procedures/{page.name}"
        at = [text.find(f"\n{part}") for part in PARTS]
        if page.name in there and (-1 in at or at != sorted(at)):
            problems.append(f"{name}: not the parts {' '.join(PARTS)}, each beginning a line, in that order")
        problems += [f"{name}: a link to {to}, which is not there"
                     for to in re.findall(r"\]\(([^)#:]+)[^)]*\)", text) if not (pages / to).exists()]
        problems += [f"{name}: `{c}` is no column of cost.py"
                     for c in re.findall(r"`(\w+_(?:per|s|mb|lines|other))`", text) if c not in cost.COLUMNS]
    return problems


def lint():
    problems, found, seen = [], sections(), {}
    for held, file, _, _, line in found:
        for n in held:
            if n in seen:
                problems.append(f"{file}:{line}: {n} heads a section twice (first: {seen[n]})")
            seen.setdefault(n, f"{file}:{line}")
    cited = 0
    for file in tracked():
        for number, line in enumerate(file.read_text(errors="replace").splitlines(), 1):
            for m in CITED.finditer(line):
                cited += 1
                if (n := m.group(1) or m.group(2)) not in seen:
                    problems.append(f"{file.relative_to(ROOT)}:{number}: {n} is cited and heads no section")
    index = {m.group(1): numbers(m.group(2)) for m in INDEXED.finditer((DOC / "README.md").read_text())}
    files = sorted(p.name for p in DOC.glob("*.md") if p.name != "README.md")
    for f in files:
        holds = sorted(n for held, file, _, _, _ in found if file == f for n in held)
        if f not in index:
            problems.append(f"docs/architecture/{f} is not in the README's index")
        elif set(index[f]) != set(holds):
            differing = sorted(set(index[f]) ^ set(holds))
            problems.append(f"docs/architecture/{f}: the README's index and the file differ in {', '.join(differing)}")
    problems += [f"the README's index names {f}, which is no file" for f in index if f not in files]
    words, allowed = retired()
    if not words:
        problems.append(f"vocabulary.md: no `{RETIRED}` with its words")
    # A word alone or as a part of a name: `frame`, `next_frame`, `FrameNumber`, `FRAMES`.
    any_of = "|".join(w.lower() for w in words) or "\0"
    banned = re.compile("|".join(rf"(?<![A-Za-z])(?i:{w})s?(?![a-z])|(?<=[a-z0-9]){w.capitalize()}s?(?![a-z])" for w in any_of.split("|")))
    fine = [(re.compile(where), re.compile(what)) for where, what, _ in ALLOWED]
    problems += procedures()
    pages = [f"procedures/{p.name}" for p in sorted((DOC / "procedures").glob("*.md"))]
    for file in tracked():
        f = str(file.relative_to(ROOT))
        text = file.read_text(errors="replace")
        if not banned.search(text):
            continue
        here = [what for where, what in fine if where.search(f)]
        for number, line in enumerate(text.splitlines(), 1):
            if f == "docs/architecture/vocabulary.md" and number in allowed:
                continue
            for what in here:
                line = what.sub("", line)
            if m := banned.search(line):
                problems.append(f"{f}:{number}: the retired word `{m[0]}`")
    for p in problems:
        print(p)
    print(f"spec: {len(seen)} numbers on {len(found)} sections in {len(files) + 1} files, {len(pages)} pages of procedures, {cited} citations, "
          f"{len(problems)} problem(s)")
    return 1 if problems else 0


def main():
    args = sys.argv[1:]
    if not args:
        return lint()
    known = by_number()
    for a in args:
        if a in known:
            file, _, text = known[a]
            print(f"docs/architecture/{file}\n{text}\n")
        else:
            print(f"no section {a}\n")
    return 0 if all(a in known for a in args) else 1


if __name__ == "__main__":
    sys.exit(main())
