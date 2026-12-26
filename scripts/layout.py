#!/usr/bin/env python3
"""The repository's layout (docs/development.md, Layout), held over the tree's files.

  scripts/layout.py                 check; prints errors, warnings and one line of totals; exit 1
                                    on an error
  scripts/layout.py --self-check    the check over planted trees

Errors: a page of docs/ over WORDS words; a directory of the first two levels without its line
in the Layout. Warnings: a source file over LINES lines; a directory of more than ENTRIES
entries whose line does not say it is `flat`. A line is "- `PATH/`: what it holds", with
`(flat)` before the colon where the directory's entries are found by name through a tool, or
`(vendored)` where what lies under it is another's: it is held to no size."""
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
PAGE = "docs/development.md"
WORDS, LINES, ENTRIES = 2500, 2000, 50
SOURCE = (".rs", ".py", ".wgsl")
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
    print(f"layout --self-check: {'ok' if not bad else 'FAILED'} ({len(cases)} cases)")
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
    for p in errors:
        print(p)
    for p in warnings:
        print(f"warning: {p}")
    print(f"layout: {len(files)} files, {len(errors)} error(s), {len(warnings)} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
