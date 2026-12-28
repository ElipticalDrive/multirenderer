#!/usr/bin/env python3
"""Quiet verification: prints only problems and one-line totals; full logs in target/logs/.
A test module far over its usual time gets a SLOW line (the history: scripts/checktimes.py).
A test process using no CPU time for MR_CHECK_HANG s (180) and not waiting for a core token is
named, its stack shown and stopped; so is one running far beyond its module's usual time, whatever
CPU it uses (`checktimes.most`; `hang --self-check` plants both, and runs wanting one place of the
machine); a cargo of a test waiting 5 minutes for a file lock is said, with who holds it.
A score worse than its record fails nothing: every run judging scores says each, whole, under a
heading of its own, though the tests passed.
Before each step (and each stage of `node`) whose usual time passes 30 s, one line says its
expected time (the median of its last passing runs); before one not run yet, that no estimate
exists yet.

  scripts/check.py [spec|layout|build|clippy|test [FILE...]|release|windows|all]...
  (a FILE named `units`: every library's and binary's own unit tests and the documentation
  examples of the libraries that are only dylibs, which no tests/ file runs)
  scripts/check.py one NAME...
  scripts/check.py node NAME [--no-record]
  scripts/check.py changed [BASE] [--no-record] [--else ARG...] | changed --self-check
  scripts/check.py records [--self-check]
  scripts/check.py counts [DIR...]
  scripts/check.py hang --self-check
  scripts/check.py ends --self-check

A run that ends, by itself, by a signal or as its caller dies, leaves no process it started
(`scripts/ends.py`).

Default: spec layout build clippy test. `layout`: the lint of where everything lies
(`scripts/layout.py`). `spec`: the lint of the constitution, docs/architecture/
(`scripts/spec.py`), and of the scripts beside it over made cases (`--self-check`), the skeletons of
`scripts/new_node.py` built too where the change touches what makes them (`SKELETONS`). `build`: the workspace and its tests in the `verify` profile
(optimised, debug assertions and overflow checks on), warnings count as failures. `clippy`:
clippy over the workspace, then over the program alone, without the parts planted for tests, every
warning a failure. Clippy brings the cross-check of one Windows
target with it (code gated by platform is otherwise seen by CI alone), begun beside clippy where
memory allows. `test`: the workspace's tests in the
`verify` profile, the binding tests among them, each test file (a module of its crate's one test
target) in processes of its own; `test FILE...` only those test files, `FILE::TEST` that test alone (e.g.
`test edits spine` for `crates/*/tests/{edits,spine}.rs`), for a step's own tests; a name may
carry its directory and `.rs` (dropped), one matching no test file of the workspace is an
error before anything is built, and a run of names in which no test ran fails. `release`:
the release build of the program, no part planted for tests in it. `windows`: zero-warning
cross-checks for both Windows targets (installed by `rust-toolchain.toml`) when named (or by `all`). `all`: everything. `one NAME...`: the
nodes named alone, side by side, each by its own test (`nodes::NAME`, of tests/nodes.rs), the one the whole run
runs: the procedure its JSON names, of its node type's `tests/`, which holds it to its known answers and to its
reference, its scores printed and guarded against its record; a
probe, having no reference of its type, through the first technique whose output it probes,
said so. By name where the run held over 4 GB of memory.
`node NAME`: everything a new node meets, cheapest first, stopping at the first
failure (the message leads with the node and the stage), the seconds of each stage
said: (0) clippy over the workspace, failing on a lint in the node's directory (its unit
tests included; a lint elsewhere is said, not failed); (a) its own unit tests
(`nodes::NAME::` of the library's tests); (b) the binding
and metadata rules asked of its directory alone (tests/node.rs: the naming rule, the
library's refusals, undeclared state reads) and the library's knobs' defaults and ranges; (c) its WGSL linted (directive lines, builtin
names at module scope, WGSL's grammar); (d) `one NAME`; (e) the tests of its type alone (its `tests/`), where it has any; (f) it stands in the place of its
type's context in the shipped pipelines or, where that cannot show it, of the smallest other that
can, at every placement its code offers (swaps.rs for the one name); (g) sampled pipelines grown
from it (sampled.rs for the one name, a few). The scores (d) made are its record, written by (d)
once all of it passed (`--no-record`: not; a worse one too, the record's diff showing it), each key below 100 %
of a node whose JSON states no loss (`Node::loss`; the test says
`unstated loss:`) printed loudly, last. Nothing is built after the tests' own build: that is what
`target/verify` holds then.
`records`: the scan of the score records against what the checks give now, by the binary built
with the feature `planted` as the tests build the library, every node checked: each node whose record lacks keys its checks
give now (`no record yet`), and each failure of the guard (failed, gone, comparing less than
recorded, or on fewer elements than now, so on older inputs), per node; it fails on any (record anew: `node NAME`; a gone key or one
comparing less: `multirenderer scores record NAME`). Worse scores are said and fail nothing.
`--self-check`: its reading of the
binary's lines, on made lines, alone.
`changed`: the gate chosen from the paths changed since BASE (default: the merge base with
origin/main; `git diff --name-only BASE` and the untracked files), one line saying which and
why: `node NAME` for each node when every path is a node's own and each is
named nowhere outside its own paths (the rule: scripts/changed.py), else the fallback, the
arguments after `--else` (default: `clippy test units binding`, the test files the change
touches, those holding the contract of the kind of part it touches, and `nodes` and `references` where it touches
code every score hangs on: not where all it touches of that is a new node instance or edge type that new
parts alone reach), and beside it `node
NAME` for each node touched or added, whatever else changed; when every path is
nodes' own but some are named elsewhere, the fallback also runs the test files naming
them. A node so gated that has no record fails, told the command that makes it. Those a changed node judges (their recorded scores are
against it) and that are not gated themselves are scored against their records in one run of
their tests, nothing recorded: one comparing less than recorded fails, as does one not scored, by
name; not run where `nodes` is among the fallback's tests, which scores every one. `--self-check`: the choice over made path lists, alone.
`MR_CHECK_PROGRESS=1` (CI sets it): each cargo run is said as it starts and as it ends, with its
seconds, its peak resident memory and the memory then available, so a run killed from outside
names where it was. `MR_CHECK_SHARD=N` (CI sets it): each test module run as processes of at
most N tests each. `MR_CHECK_PART=I/N` (CI sets it): every N-th of the test processes, from the
I-th, so N machines hold the whole run between them. `counts [DIR...]` (CI's last job, over the
shares' uploaded logs; locally over target/logs): the counts divided tests report
(`mr_core::scoring::whole_count`; every name found in any share's file) summed over the N shares'
files `counts-I-of-N.txt` found under the directories; it fails naming a count that sums to zero, a share without its file
or without a count another share has (a killed or red share), and a directory with no counts at all."""
import collections
import concurrent.futures
import contextlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import threading
import time

import checktimes
import ends

# Each line as it is printed: through a pipe (CI's log) the totals otherwise wait in the buffer
# until the end, and a killed run shows none of them.
sys.stdout.reconfigure(line_buffering=True)

ROOT = pathlib.Path(__file__).resolve().parents[1]
if {"-h", "--help"} & set(sys.argv[1:]):
    sys.exit(print(__doc__))
# Whatever this run starts ends with it, however it ends.
release = ends.keep()
if sys.argv[1:2] == ["ends"]:
    sys.exit(ends.main(sys.argv[2:], __file__))
# What cargo builds for the program as it is shipped: it and the crates it is made of, not the
# whole workspace, whose mr-testing asks for the parts planted for tests.
PROGRAM = ["-p", "multirenderer"]
logs = ROOT / "target" / "logs"
logs.mkdir(parents=True, exist_ok=True)
what = sys.argv[1:] or ["spec", "layout", "build", "clippy", "test"]
changed_args = []
if what[0] == "changed":
    what, changed_args = ["changed"], what[1:]
if what[0] == "one" and len(what) < 2:
    sys.exit("one: name a node")
if what[0] == "records" and what[1:] not in ([], ["--self-check"]):
    sys.exit("records: no argument but perhaps --self-check")
if what[0] == "node" and len(what) not in (2, 3) or what[0] == "node" and what[2:] not in ([], ["--no-record"]):
    sys.exit("node: name one node (and perhaps --no-record)")
if "all" in what:
    what = ["spec", "layout", "build", "clippy", "test", "release", "windows"]
STEPS = {"spec", "layout", "build", "clippy", "test", "release", "windows"}
# Clippy brings a Windows cross-check with it: code gated by platform is otherwise seen by CI
# alone. Brought so, it checks one target (the code gated by `windows` is the same for both, and
# the second costs as much again: 15 s of CPU after a one-line change in a node); `windows`
# named, or `all`, checks both.
TARGETS = ("x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc")
if "windows" not in what:
    TARGETS = TARGETS[:1]
if "clippy" in what and "windows" not in what:
    what.insert(what.index("clippy") + 1, "windows")
# Test files named after `test`: run only those.
files = []
for i, w in enumerate(what):
    if w not in STEPS and i and (what[i - 1] == "test" or what[i - 1] in files):
        files.append(w)
what = [w for w in what if w not in files]
if what[0] not in ("one", "node", "records", "changed", "counts", "hang"):
    # Before anything runs: a word left out (`clippy units` for `clippy test units`) costs no run.
    if unknown := [w for w in what if w not in STEPS]:
        sys.exit(f"unknown: {' '.join(unknown)} (test files are named after `test`)")
files = [os.path.basename(f).removesuffix(".rs") for f in files]
# The test files named, and of those of which single tests alone are (`FILE::TEST`), which.
modules = [f.split("::")[0] for f in files]
SINGLE = {m: {f for f in files if f.startswith(f"{m}::")} for m in modules if m not in files}


def test_targets():
    """Each test file's module and the test targets holding one of its name (two crates may
    each have a `boundary.rs`), as {module: [target]}: a crate whose manifest says `autotests = false` has its `[[test]]` targets, every other file of its
    `tests/` a module of its one target (its root's guard test holds that each is listed), the
    root itself standing for the tests at its top; elsewhere each file is a target of its own."""
    import tomllib
    out = collections.defaultdict(list)
    for manifest in [ROOT / "Cargo.toml", *sorted(ROOT.glob("crates/*/Cargo.toml"))]:
        package = tomllib.loads(manifest.read_text())
        files = sorted((manifest.parent / "tests").glob("*.rs"))
        if package["package"].get("autotests", True):
            for f in files:
                out[f.stem].append(f.stem)
            continue
        roots = {pathlib.Path(t.get("path", f"tests/{t['name']}.rs")).stem: t["name"] for t in package.get("test", [])}
        if len(roots) != 1:
            sys.exit(f"{manifest}: autotests off, but not one [[test]] target: {sorted(roots)}")
        (target,) = roots.values()
        for f in files:
            out[f.stem].append(target)
    return dict(out)


TARGETS_OF = test_targets()


def exact(module, *names):
    """The arguments of cargo test running the tests `names` of `module` alone."""
    (target,) = TARGETS_OF[module]
    return ["--test", target, "--", "--exact", *(n if module == target else f"{module}::{n}" for n in names)]


known = set(TARGETS_OF) | {"units"}
if missing := [f for f in modules if f not in known]:
    sys.exit(f"no such test file: {' '.join(missing)}")


START = time.monotonic()


def summed(dirs):
    """The problems of the counts under `dirs` (files `counts-I-of-N.txt`, lines `name<TAB>n`),
    one line each, and the sums by name: shares missing, counts missing from a share, counts
    summing to zero."""
    files = {}
    for d in dirs:
        for f in pathlib.Path(d).rglob("counts-*-of-*.txt"):
            m = re.fullmatch(r"counts-(\d+)-of-(\d+)\.txt", f.name)
            files.setdefault(int(m[2]), {}).setdefault(int(m[1]), []).append(f)
    if not files:
        return ["no counts-I-of-N.txt file at all: no share reported (the shares were killed or ran no test)"], {}
    if len(files) > 1:
        return [f"shares of different divisions: {sorted(files)}"], {}
    (n, held), = files.items()
    problems = [f"share {i}/{n}: no counts file (killed, or red before reporting)" for i in range(n) if i not in held]
    reported = {}
    for i, fs in sorted(held.items()):
        got = {}
        for f in fs:
            for line in f.read_text().splitlines():
                name, _, v = line.rpartition("\t")
                got[name] = got.get(name, 0) + int(v)
        reported[i] = got
    # Every name found in any share's file is a count: each share must have written it (a share
    # that ran no item of it writes 0), and it must sum to more than zero.
    sums = {c: sum(got.get(c, 0) for got in reported.values()) for got in reported.values() for c in got}
    if not sums:
        problems.append("no count in any share's file")
    for i, got in reported.items():
        problems += [f"share {i}/{n}: reported no count '{c}'" for c in sums if c not in got]
    problems += [f"count '{c}' is zero over all {n} shares" for c, v in sums.items() if v == 0 and not any(c in p for p in problems)]
    return problems, sums


if what[0] == "counts":
    problems, sums = summed(what[1:] or [logs])
    print("counts: " + "; ".join(f"{c} = {v}" for c, v in sums.items()) if sums else "counts: none")
    for p in problems:
        print(f"!!! {p}")
    sys.exit(1 if problems else 0)


def took():
    """The seconds since the last totals line (the step just done), for the line."""
    global START
    now = time.monotonic()
    s, START = now - START, now
    return f"{s:.0f} s"


# The NVIDIA driver's shader cache for the runs, of their own and larger than the shared one
# (~/.cache/nvidia, 1 GB, kept full by everything else, so the tests' ~1800 pipelines of one
# binary were compiled anew each run): references.rs values_made_for_a_case_meet_it spent 717
# CPU-s, 421 s of them building pipelines, then 377 CPU-s, 14 s building, its cache warm. Kept
# across worktrees; the driver drops the oldest beyond the size. Set by hand, they are kept.
SHADERS = pathlib.Path(os.environ.get("XDG_CACHE_HOME") or pathlib.Path.home() / ".cache")
SHADERS = SHADERS / "mr-shaders"


PROGRESS = os.environ.get("MR_CHECK_PROGRESS") == "1"
BEGAN = time.monotonic()


def memory():
    """The memory available and the total, as `available/total MB` ('' where /proc says none)."""
    try:
        info = dict(line.split(":", 1) for line in open("/proc/meminfo"))
    except OSError:
        return ""
    mb = lambda k: int(info[k].split()[0]) // 1024 if k in info else 0
    return f"{mb('MemAvailable')}/{mb('MemTotal')} MB"


def progress(text):
    """Says `text` with the run's minutes and the memory available, under `MR_CHECK_PROGRESS`."""
    if PROGRESS:
        print(f"[{(time.monotonic() - BEGAN) / 60:5.1f} min, {memory()} free] {text}", flush=True)


@contextlib.contextmanager
def queued():
    """While it waits for a place this checkout holds no part of the machine: a file named by this
    process stands in `MR_QUEUED` (a directory; unset: nothing), so that whoever limits this
    run's time need not count the wait."""
    at = os.environ.get("MR_QUEUED")
    mark = pathlib.Path(at) / str(os.getpid()) if at and pathlib.Path(at).is_dir() else None
    if mark:
        mark.touch()
    try:
        yield
    finally:
        if mark:
            mark.unlink(missing_ok=True)


# Memory that must be available for a build to start beside another (GB): rustc on mr_parts takes
# 1.6 (2026-12-23), a build's rustcs together a few times that, and the one running may not have
# taken its own yet. A checkout of before a hit field was one type takes 10.
BESIDE_GB = 12


def available_gb():
    try:
        kb = re.search(r"MemAvailable:\s+(\d+)", pathlib.Path("/proc/meminfo").read_text())
        return int(kb[1]) / (1 << 20)
    except (OSError, TypeError):
        return 0.0


def place(names, waits_for, at=None, available=available_gb, say=print, shared=False):
    """Holds a place among all checkouts of the machine until the file returned is closed: the first
    of the lock files `names` (each with the GB of memory that must be available to take it) that is
    free, or held by others `shared` as this one is. Who waits 5 s says so once, and for what
    (`waits_for`). No process started inherits the file: a run killed holds nothing."""
    import fcntl
    at = pathlib.Path(at or os.environ.get("XDG_RUNTIME_DIR") or "/tmp")
    began, said = time.monotonic(), False
    with queued():
        while True:
            for name, gb in names:
                if gb and available() < gb:
                    continue
                f = open(at / name, "w")
                try:
                    fcntl.flock(f, (fcntl.LOCK_SH if shared else fcntl.LOCK_EX) | fcntl.LOCK_NB)
                    return f
                except OSError:
                    f.close()
            if not said and time.monotonic() - began >= 5:
                said = True
                say(f"waiting for {waits_for}")
            time.sleep(1)


# `target/verify` holds one library of a name, whatever features it was built with: the program's own
# build puts the one without the parts planted for tests there, and a test process started then
# dies of an undefined symbol. All else built there is of the whole workspace: one library.
LIBRARY = [("library.lock", 0)]


def library_kept():
    """Keeps the tests' library in `target/verify` until closed; any number of runs at once."""
    return place(LIBRARY, "this tree's build of the program without the planted parts", ROOT / "target", shared=True)


def program_left():
    """Leaves the program without the parts planted for tests in `target/verify`, once no test of
    this tree runs. Not in a worktree: the tests' build left a program there that starts."""
    if (ROOT / ".git").is_dir():
        with place(LIBRARY, "the tests running in this tree, whose library the program's build replaces", ROOT / "target"):
            cargo(["build", "-q", *PROGRAM, "--profile", "verify"], logs / "test-rebuild.log")


def builder(args):
    """Holds one of the machine's three places for an optimised build ([`place`]) while `args` is
    one: the first always, the others only with `BESIDE_GB` of memory available, so that the kernel
    never kills one."""
    if args[0] != "build" and "--no-run" not in args:
        return contextlib.nullcontext()
    names = [("mr-check-build.lock", 0), ("mr-check-build-2.lock", BESIDE_GB), ("mr-check-build-3.lock", BESIDE_GB)]
    return place(names, "another checkout's build")


# The test modules holding the most memory, run one at a time on the machine, with the GB that must be
# available for one to begin, twice its peak: `nodes` holds 6, `references` 3.7 (2026-12-27; 41.6 and killed
# while two generators' ranges ended at a billion cells).
HEAVY = {"references": 8, "nodes": 12}


def heavy(module):
    """Holds the machine's one place for a module of `HEAVY` ([`place`]) while `module` is one. A run
    in shards (CI's, alone on its machine) is bounded by them and waits for nothing."""
    if module not in HEAVY or SHARD > 0:
        return contextlib.nullcontext()
    gb = HEAVY[module]
    return place([("mr-check-memory.lock", gb)], f"{gb} GB of memory for {module}, and no other checkout's run of its size")


# Past this (GB) the check of a node alone is said to hold much (`one`).
MUCH_GB = 4


def says_much(names, gb):
    """That one process checking the nodes `names` held `gb` GB, by name, where that is much; else ''."""
    if gb <= MUCH_GB:
        return ""
    return (f"HOLDS MUCH, failing nothing: checking {' '.join(names)} took {gb:.0f} GB (usual: under {MUCH_GB}); "
            "every check of the library runs it beside the others: is an end of a knob's range too far out?")


# A test binary (with its children) using next to no CPU time (under 0.5 s: threads that only
# poll) for HANG seconds, while none of
# its processes waits for a core token of another checkout (it holds the file `waiting` of the
# core tokens open then) and none is a cargo waiting for a lock on a target directory held outside
# them (two tests that build hosts, after a change of the library), the waits that may last long,
# is hung: its running tests named,
# its threads' stacks shown as far as our own crates, and it is stopped (cargo counts it failed).
# 180 s: a test using the GPU waits seconds on it, and its driver threads spin meanwhile.
# One whose threads poll more than that is seen by its time alone: hung too is what has run, those
# waits not counted, for longer than `checktimes.most` gives its module.
HANG = float(os.environ.get("MR_CHECK_HANG", "180"))
# A cargo of a test waiting this long (s) for such a lock is said once, with who holds it.
HELD = 300


def lock_holder(k):
    """The process holding the file lock that process `k` is blocked on (0: not listed), or None
    where it is blocked on none: the kernel lists who waits for a lock behind `->`, under the
    number of the one holding it."""
    try:
        lines = [l.split() for l in open("/proc/locks")]
    except OSError:
        return None
    number = next((l[0] for l in lines if l[1] == "->" and l[5] == str(k)), None)
    return number and next((int(l[4]) for l in lines if l[0] == number and l[1] != "->"), 0)


def who(k):
    """Process `k` in words: its command, its directory and, where a test started it (a thread
    named by its test, cut to 15 bytes), that test, by the names its binary was asked to run."""
    read = lambda p, f: pathlib.Path(f"/proc/{p}/{f}").read_text(errors="replace")
    try:
        said = f"process {k} ({' '.join(read(k, 'cmdline').split(chr(0)))[:120]}) in {os.readlink(f'/proc/{k}/cwd')}"
        stat = read(k, "stat")
        parent = int(stat[stat.rindex(")") + 2:].split()[1])
        for t in os.listdir(f"/proc/{parent}/task"):
            if str(k) in read(parent, f"task/{t}/children").split():
                name = read(parent, f"task/{t}/comm").strip()
                asked = [a for a in read(parent, "cmdline").split(chr(0)) if "::" in a and a.startswith(name)]
                return f"{said}, started by {parent}, {'test ' + ' or '.join(asked) if asked else 'thread ' + name}"
        return said
    except (OSError, ValueError):
        return f"process {k}"


def hang_watch(pid, limit, stop, log=None, poll=5.0, held=HELD, say=print, most=checktimes.UNKNOWN):
    """Watches the processes below `pid` until `stop` is set; returns the report if it ended a
    hang (the processes killed), else None: no CPU time used for `limit` s, or `most` s run, the
    waits for others (a core token, a lock held elsewhere) in neither. A cargo of theirs waiting `held` s for a lock is
    said by `say`, with who holds it."""
    def below():
        kids = collections.defaultdict(list)
        for d in os.listdir("/proc"):
            try:
                st = open(f"/proc/{d}/stat").read()
                kids[int(st[st.rindex(")") + 2:].split()[1])].append((int(d), st))
            except (OSError, ValueError):
                pass
        out, todo = [], [pid]
        while todo:
            for k, st in kids[todo.pop()]:
                out.append((k, sum(map(int, st[st.rindex(")") + 2:].split()[11:15]))))
                todo.append(k)
        return out
    def locked(k):
        try:
            return any(os.readlink(f"/proc/{k}/fd/{d}").endswith("mr-cores/waiting")
                       for d in os.listdir(f"/proc/{k}/fd"))
        except OSError:
            return False
    def queued(k):
        """Who holds the file lock a cargo is blocked on, or None."""
        try:
            return lock_holder(k) if open(f"/proc/{k}/comm").read().strip() == "cargo" else None
        except OSError:
            return None
    ticks = os.sysconf("SC_CLK_TCK") / 2
    last, since = None, time.monotonic()
    ran, seen = 0.0, since  # The seconds run, no wait among them, up to when it was last looked at.
    waits = {}  # Each waiting cargo: the holder, since when, whether said.
    while not stop.wait(poll):
        ps = below()
        cpu = dict(ps)
        holders = {k: h for k in cpu if (h := queued(k)) is not None}
        waits = {k: waits[k] if k in waits and waits[k][0] == h else [h, time.monotonic(), False] for k, h in holders.items()}
        for k, w in waits.items():
            if not w[2] and time.monotonic() - w[1] >= held:
                w[2] = True
                say(f"{log.name if log else pid}: a cargo has waited {held:.0f} s for a lock held by {who(w[0])}")
        # One held among these processes themselves is no wait for others: its holder is as still.
        waiting = any(locked(k) for k in cpu) or any(h not in cpu for h in holders.values())
        now = time.monotonic()
        ran, seen = ran + (0 if waiting else now - seen), now
        if (last is None or cpu.keys() != last.keys() or sum(cpu.values()) - sum(last.values()) > ticks
                or waiting):
            last, since = cpu, now
        why = (f"no CPU time used for {limit:.0f} s" if now - since >= limit else
               f"still running after {ran:.0f} s, far beyond its usual time," if ran >= most else None)
        if ps and why:
            text = log.read_text(errors="replace") if log else ""
            names = re.findall(r"test (\S+) has been running for over", text)
            out = [f"HANG: {why} and no wait for a core token or cargo's lock; "
                   f"tests still running: {', '.join(names) or 'unknown (none over 60 s said)'}"]
            for k, _ in ps:
                r = (subprocess.run(["eu-stack", "-p", str(k)], capture_output=True, text=True)
                     if shutil.which("eu-stack") else None)
                out += [f"  {k}: {l.strip()}" for l in (r.stdout.splitlines() if r else [])
                        if re.search(r"\bmr_\w+", l)] if r else ["  (no eu-stack: no stacks)"]
            for k, _ in ps:
                with contextlib.suppress(OSError):
                    os.kill(k, 9)
            return "\n".join(out)


def place_self_check():
    """Of two planted runs wanting one place ([`place`]) the second begins only once the first has
    ended, and one lacking its memory only once that is available; each waiting is marked as
    queued meanwhile and says so once. Two sharing a place hold it at once, and one wanting it alone
    waits for the last, a run killed, though what it started lives on. A node's check holding much
    is said by its name."""
    import tempfile
    at = pathlib.Path(tempfile.mkdtemp())
    (at / "queued").mkdir()
    free, said, was = [8.0], [], os.environ.get("MR_QUEUED")
    os.environ["MR_QUEUED"] = str(at / "queued")
    take = lambda: place([("planted.lock", 4)], "the planted place", at, lambda: free[0], said.append)
    ok = True
    try:
        with concurrent.futures.ThreadPoolExecutor(1) as pool:
            first = take()
            for let_in in (first.close, lambda: free.__setitem__(0, 8.0)):
                said.clear()
                run = pool.submit(take)
                time.sleep(7)
                ok &= not run.done() and said == ["waiting for the planted place"] and any((at / "queued").iterdir())
                let_in()
                run.result(timeout=10).close()
                ok &= len(said) == 1 and not any((at / "queued").iterdir())
                free[0] = 2.0
            said.clear()
            share = lambda: place([("shared.lock", 0)], "a planted share", at, say=said.append, shared=True)
            share().close()
            holds = ("import fcntl, subprocess, sys, time; f = open(sys.argv[1]); fcntl.flock(f, fcntl.LOCK_SH); "
                     "print(subprocess.Popen(['sleep', '60'], stdout=subprocess.DEVNULL).pid, flush=True); time.sleep(60)")
            other = subprocess.Popen([sys.executable, "-c", holds, str(at / "shared.lock")], stdout=subprocess.PIPE, text=True)
            left = int(other.stdout.readline())
            share().close()
            run = pool.submit(place, [("shared.lock", 0)], "the planted shares", at, say=said.append)
            time.sleep(7)
            ok &= not run.done() and said == ["waiting for the planted shares"]
            other.kill()
            other.wait()
            run.result(timeout=10).close()
            os.kill(left, 9)
    finally:
        os.environ.pop("MR_QUEUED")
        if was is not None:
            os.environ["MR_QUEUED"] = was
    much = says_much(["planted"], 2 * MUCH_GB)
    ok &= " planted " in much and says_much(["planted"], MUCH_GB / 2) == ""
    print(f"place --self-check: {'ok' if ok else 'FAILED'}")
    return int(not ok)


def hang_self_check():
    """A planted process blocked on a pipe is stopped, and one blocked on a file lock, and a cargo
    blocked on one held beside it by a process as still, and one that uses CPU time all along but
    runs beyond the most it may, its test named; one spinning within it, one that spins and marks
    all along that it waits for a core token, one marking that it waits
    for a core token, a cargo blocked on a lock held elsewhere are not: of that one alone is said
    who holds the lock."""
    import fcntl
    import tempfile
    here = pathlib.Path(tempfile.mkdtemp()) / "mr-cores"
    here.mkdir()
    code = {"pipe": "import os; os.read(os.pipe()[0], 1)",
            "spin": "while True: pass",
            "far": "while True: pass",
            "queued": f"f = open({str(here / 'waiting')!r}, 'w')\nwhile True: pass",
            "token": f"import time; f = open({str(here / 'waiting')!r}, 'w'); time.sleep(60)"}
    held = open(here / "lock", "w")
    fcntl.flock(held, fcntl.LOCK_EX)
    code["lock"] = code["cargo"] = f"import fcntl; fcntl.flock(open({str(here / 'lock')!r}), fcntl.LOCK_EX)"
    (here / "cargo").symlink_to(sys.executable)  # a process is named by the file it was started from
    beside = f"import fcntl, os; f = open({str(here / 'beside')!r}, 'w'); fcntl.flock(f, fcntl.LOCK_EX); "
    code["beside"] = (beside + f"os.fork() or (f.close(), os.execv({str(here / 'cargo')!r}, ['cargo', '-c', "
                      f"{beside!r}])); os.read(os.pipe()[0], 1)")
    log = here / "test-planted.log"
    log.write_text("test planted::polls has been running for over 60 seconds\n")
    most = {"far": 2, "queued": 2}
    got, said = {}, {}
    def plant(k, c):
        program = here / "cargo" if k == "cargo" else sys.executable
        p = subprocess.Popen(["sh", "-c", f"{program} -c \"$0\"; true", c],
                             start_new_session=True)
        stop = threading.Event()
        t = threading.Timer(4, stop.set)
        t.start()
        got[k] = hang_watch(p.pid, 2, stop, log if k in most else None, poll=0.5, held=1,
                            say=said.setdefault(k, []).append, most=most.get(k, checktimes.UNKNOWN))
        t.cancel()
        with contextlib.suppress(OSError):
            os.killpg(p.pid, 9)
        p.wait()
    with concurrent.futures.ThreadPoolExecutor(len(code)) as pool:
        list(pool.map(lambda case: plant(*case), code.items()))
    ok = got["pipe"] is not None and got["spin"] is None and got["token"] is None
    ok = ok and got["lock"] is not None and got["cargo"] is None and got["beside"] is not None
    ok = ok and "still running after" in (got["far"] or "") and "planted::polls" in got["far"] and got["queued"] is None
    ok = ok and len(said["cargo"]) == 1 and f"process {os.getpid()} " in said["cargo"][0] and not said["spin"]
    print(f"hang --self-check: {'ok' if ok else 'FAILED'}")
    if got["pipe"]:
        print(got["pipe"])
    print(got["far"] or "one using CPU time all along was let run on")
    print("\n".join(said["cargo"]))
    return int(not ok)


if sys.argv[1:] == ["hang", "--self-check"]:
    sys.exit(hang_self_check() | place_self_check())


def cargo(args, log, env=None, most=checktimes.UNKNOWN):
    """Runs cargo; its tests are stopped as hung after `most` s ([`hang_watch`])."""
    with builder(args), library_kept() if args[0] == "test" and "--no-run" not in args else contextlib.nullcontext():
        return cargo_now(args, log, env, most)


# The most memory (GB) one process of each cargo run held, by its log's name.
PEAKS = {}


def cargo_now(args, log, env, most):
    SHADERS.mkdir(parents=True, exist_ok=True)
    cache = {"__GL_SHADER_DISK_CACHE_PATH": str(SHADERS),
             "__GL_SHADER_DISK_CACHE_SIZE": str(4 << 30),
             # What nodes of a test's program keep on disk is not among the user's.
             "MR_DATA_DIR": str(ROOT / "target" / "kept-data"),
             # glibc keeps one arena per thread and does not give freed memory back; tests
             # spawning hundreds of short-lived threads held 11.5 GB where 4.6 GB was in use.
             # Fewer than the cores working, their threads wait for the allocator's lock: on 16,
             # references_match_themselves switched 30 million times with 8, 1.4 million with 16
             # (at most 6.2 GB held with 8, 7.3 GB with 16).
             "MALLOC_ARENA_MAX": str(min(16, os.cpu_count() or 8))}
    progress(f"start {log.name}")
    began = time.monotonic()
    with open(log, "w") as f:
        p = subprocess.Popen(["cargo", *args], cwd=ROOT, stdout=f, stderr=subprocess.STDOUT,
                             env={**cache, **os.environ, **(env or {})})
        # wait4's peak is the largest of cargo and the processes it waited for (the test binary).
        stop = threading.Event()
        watch = args[0] == "test" and "--no-run" not in args
        hung = []
        if watch:
            t = threading.Thread(target=lambda: hung.append(hang_watch(p.pid, HANG, stop, log, most=most)))
            t.start()
        _, w, use = os.wait4(p.pid, 0)
        stop.set()
        if watch:
            t.join()
        p.returncode = s = os.waitstatus_to_exitcode(w)
        PEAKS[log.name] = use.ru_maxrss / (1 << 20)
    if hung and hung[0]:
        print(f"{log.name}: {hung[0]}", flush=True)
        with open(log, "a") as f:
            f.write(f"\n{hung[0]}\n")
    progress(f"end {log.name}: status {s}, {time.monotonic() - began:.0f} s, "
             f"peak {PEAKS[log.name]:.1f} GB")
    text = log.read_text(errors="replace")
    if s != 0 and "(signal: 9, SIGKILL" in text:
        print(f"{log.name}: the compiler was killed (SIGKILL), most likely for lack of memory "
              f"({memory()} free now): nothing is shown about the code, run it again", flush=True)
    return s, text


# Test modules run at once (up to JOBS cargo processes, the longest first; a crate's tests are one
# target, each file of its `tests/` a module, run as processes of its own names): each is its own
# process with its own temporary files, and what they share (the GPU, the cores) they already
# share between the threads of one binary. Run one after the other they took 300 s, 112 s of
# them `spine` and 54 s `asynchronous`.
# Runs of several checkouts at once share the cores as tokens (mr_core::cores) and wait for
# nothing else: two at once (cases, spine, binding, node, swaps) took 61 and 66 s, where one
# place for the runs holding heavy modules made it 42 and 88 s, and a place held only while such
# a module ran 81 and 85 s.
JOBS = max(2, min(6, (os.cpu_count() or 4) // 4))
LONGEST = ("nodes", "references", "swaps", "fuzz", "sampled", "spine", "cases")


# Where no real GPU holds the devices' memory (CI's lavapipe), a test binary's resident memory
# grows with the tests it has run: references grew ~0.5 GB a minute to 14.6 GB of the runner's
# 16 GB and the runner was ended (on NVIDIA it stays at 0.7 GB). MR_CHECK_SHARD=N runs every
# binary as processes of at most N tests each, so none holds what all its tests left.
SHARD = int(os.environ.get("MR_CHECK_SHARD", "0"))


# Tests that divide themselves over CI's shares (`mr_core::scoring::my_share`: each runs its
# slice of its items, by MR_CHECK_PART): every share runs each of them, in a process of its own,
# and the dealing of the other test processes leaves them out. Declare a test that divides
# itself here.
DIVIDED = {
    "references::values_made_for_a_case_meet_it",
}


def listed(flags, targets):
    """The test names of each module of `targets` (one `--list` per target), as {module: names}:
    a target's names grouped by their first path segment, a name at its root's top under the
    target's name."""
    out = collections.defaultdict(list)
    for target in targets:
        with library_kept():
            r = subprocess.run(["cargo", "test", "-q", *flags, "--test", target, "--", "--list"],
                               cwd=ROOT, capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"the tests of {target} could not be listed:\n{r.stderr[-3000:]}")
        for l in r.stdout.splitlines():
            if l.endswith(": test"):
                name = l[:-len(": test")]
                head = name.split("::", 1)[0]
                into = out[head if "::" in name and target in TARGETS_OF.get(head, []) else target]
                # Two targets' tests of one name are one name to `--exact`, run in both.
                if name not in into:
                    into.append(name)
    return out


def shards(name, tests):
    """The test-name lists of the processes of module `name` ([None]: one process, all of its
    target; a module of a target of many runs its own names): processes of at most `SHARD`
    tests where it is set, each test of `DIVIDED` one of its own."""
    whole = [m for m, targets in TARGETS_OF.items() if name in targets] == [name] and name not in SINGLE
    if SHARD <= 0 or len(tests) <= SHARD:
        return [None] if whole else [tests]
    divided = [[t] for t in tests if t in DIVIDED]
    tests = [t for t in tests if t not in DIVIDED]
    k = -(-len(tests) // SHARD)
    return [tests[i::k] for i in range(k)] + divided


# One machine of CI cannot run every test inside its time (on lavapipe `references` alone took
# over 75 minutes of a 90 minute job, its longest tests 40 minutes each). MR_CHECK_PART=I/N runs
# every N-th of the test processes, from the I-th: N machines, each with a share, hold the whole.
PART = tuple(map(int, os.environ.get("MR_CHECK_PART", "0/1").split("/")))


# A test opening a device anew more often than this (none of its programs or `mr_core::Keep`s
# holding it between its programs, each opening ~0.2 s when alone) is a problem: it should
# hold a keep. The core writes each opening where `MR_OPENS` says, with the opening thread's
# name (the test's) and id; counted per thread.
OPENS = 8


def opened(path, binary):
    """The lines of `test result` failures for the tests of `path`'s openings over `OPENS`."""
    lines = path.read_text().splitlines() if path.exists() else []
    # Worker processes append to one file at once: a line they interleaved is not counted.
    fields = (l.split("\t") for l in lines)
    counts = collections.Counter(tuple(f[:2]) for f in fields if len(f) == 3)
    return "".join(f"devices opened anew: {binary}: {t or '(unnamed thread)'}: {n} times (hold a mr_core::Keep)\n"
                   for (t, _), n in sorted(counts.items()) if n > OPENS)


# Modules that run alone, after the others (and in CI's shares on the first only), each for a
# reason: the editor's `timing` holds the tests whose assertion is a bound on wall time, which a
# neighbour busy beside them lengthens, so its tests also run one at a time (ALONE's value: the
# arguments after `--`).
ALONE = {"timing": ["--test-threads=1"]}


# Modules each of whose tests is a check: as many at once as `mr_core::scoring::each_at_once` does items, one
# per core, or as `MR_CHECK_AT_ONCE` says (CI's, for the memory each holds).
ONE_A_TEST = {"nodes": [f"--test-threads={os.environ.get('MR_CHECK_AT_ONCE') or max(1, (os.cpu_count() or 2) // 2)}"]}


# Modules that take no core tokens (`MR_CORES=0`, mr_core::cores): their tests make many short
# checks one after the other, seconds of CPU in all, and each would queue anew behind the long
# pieces of others. `fuzz` stood 1200 s so in a landing under load, for 6 s of its own (2026-12-27).
UNQUEUED = {"fuzz"}


# GPU memory (GB) that must be free for a test process to start: one takes up to 0.7 (2026-12-24),
# and those just started may not have taken theirs. Three checkouts' tests and four workers' filled
# 8 GB, and a device that cannot be opened reads as a fault of the code.
GPU_FREE_GB = 2


def gpu_free_gb():
    """The GPU memory free, by the driver's tool; None where there is none (no NVIDIA GPU)."""
    try:
        out = subprocess.run(["nvidia-smi", "--query-gpu=memory.free", "--format=csv,noheader,nounits"],
                             capture_output=True, text=True, timeout=20).stdout
        return min(int(l) for l in out.split()) / 1024
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return None


def gpu_room(name, longest=600):
    """Returns once the GPU has room for one more test process, among all checkouts, or after
    `longest` seconds (what fills it may be no test of ours). They are let through one at a time,
    each given a moment to take its memory where little is left."""
    if (free := gpu_free_gb()) is None:
        return
    import fcntl
    began = time.monotonic()
    with open(pathlib.Path(os.environ.get("XDG_RUNTIME_DIR") or "/tmp") / "mr-check-gpu.lock", "w") as f:
        fcntl.flock(f, fcntl.LOCK_EX)
        while (free := gpu_free_gb()) is not None and free < GPU_FREE_GB and time.monotonic() - began < longest:
            time.sleep(2)
        if free is not None and free < 2 * GPU_FREE_GB:
            time.sleep(3)
    if (waited := time.monotonic() - began) >= 120:
        print(f"{name} waited {waited:.0f} s for room on the GPU", flush=True)


def dylib_examples(flags):
    """Runs the documentation examples of every library that is only a dylib, which `cargo test
    --doc` passes over saying nothing: `rustdoc --test` against the tests' build, each
    dependency by the file cargo says it built. Returns [(status, log)], one per library."""
    s, t = cargo(["test", *flags, "--no-run", "--message-format=json"], logs / "test-artifacts.log")
    if s != 0:
        return [(s, t)]
    built, places, out_dirs = {}, set(), {}
    for l in t.splitlines():
        if l.startswith('{"reason":"build-script-executed"'):
            a = json.loads(l)
            out_dirs[a["package_id"]] = a["out_dir"]
        if l.startswith('{"reason":"compiler-artifact"'):
            a = json.loads(l)
            places |= {str(pathlib.Path(f).parent) for f in a["filenames"]}
            if not a["profile"]["test"] and not {"custom-build", "bin", "example"} & set(a["target"]["kind"]):
                built[a["package_id"]] = (a["target"]["name"].replace("-", "_"), a["filenames"][0])
    say = lambda *a: subprocess.run(a, cwd=ROOT, capture_output=True, text=True, check=True).stdout
    meta = json.loads(say("cargo", "metadata", "--format-version", "1"))
    needs = {n["id"]: [d["pkg"] for d in n["deps"]] for n in meta["resolve"]["nodes"]}
    libs = ROOT / "target" / "verify"
    var = {"win32": "PATH", "darwin": "DYLD_FALLBACK_LIBRARY_PATH"}.get(sys.platform, "LD_LIBRARY_PATH")
    held = [str(libs), str(libs / "deps"), say("rustc", "--print", "target-libdir").strip(), os.environ.get(var, "")]
    env = {**os.environ, var: os.pathsep.join(filter(None, held))}
    def run(p, target):
        name = target["name"].replace("-", "_")
        externs = [a for d in {p["id"], *needs[p["id"]]} if d in built for a in ("--extern", "=".join(built[d]))]
        command = ["rustdoc", "--test", target["src_path"], "--edition", target["edition"], "--crate-name", name,
                   "-C", "prefer-dynamic", *(f"-Ldependency={d}" for d in sorted(places)), *externs]
        log = logs / f"test-examples-{name}.log"
        # What cargo tells the library's own code as it compiles.
        told = {"CARGO_MANIFEST_DIR": str(pathlib.Path(p["manifest_path"]).parent), "OUT_DIR": out_dirs.get(p["id"], "")}
        with open(log, "w") as f:
            try:
                s = subprocess.run(command, cwd=ROOT, env={**env, **told}, stdout=f, stderr=subprocess.STDOUT, timeout=HANG).returncode
            except subprocess.TimeoutExpired:
                s = 1
        t = log.read_text(errors="replace")
        if s != 0 and "test result: FAILED" not in t:
            t += f"\ntest result: FAILED. 0 passed; 1 failed; 0 ignored (the examples of {name} died)\n"
        return s, t
    found = [(p, target) for p in meta["packages"] if p["id"] in meta["workspace_members"]
             for target in p["targets"] if target["crate_types"] == ["dylib"]]
    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        return list(pool.map(lambda f: run(*f), found))


def run_tests(files):
    """Runs the tests' modules (every `tests/*.rs` of the workspace, or just `files`), each in
    processes of its own, and, for all, the libraries' and documentation's tests, concurrently;
    returns (status, logs). Each is `--workspace --test TARGET` as the whole run is, so every one
    uses the same feature set and the dylibs stay as built."""
    flags = ["--workspace", "--profile", "verify"]
    s, t = cargo(["test", "-q", *flags, "--no-run"], logs / "test-build.log")
    if s != 0:
        return s, t
    wanted = [m for m in sorted(TARGETS_OF) if not files or m in files]
    tests = listed(flags, sorted({t for m in wanted for t in TARGETS_OF[m]}))
    for m, only in SINGLE.items():
        if gone := sorted(only - set(tests[m])):
            return 1, f"test result: FAILED. 0 passed; {len(gone)} failed; 0 ignored (no such test: {' '.join(gone)})\n"
        tests[m] = sorted(only)
    # A file named that holds no test (a target's root, a file its root does not list) is said:
    # beside others that run it would pass unseen.
    if empty := [m for m in wanted if files and not tests[m]]:
        return 1, f"test result: FAILED. 0 passed; {len(empty)} failed; 0 ignored (no test of its own in: {' '.join(empty)})\n"
    for old in logs.glob("counts-*-of-*.txt"):
        old.unlink()
    # The longest first, by this machine's history (a module started late that takes as long as
    # the rest together sets the run's time); without a history, `LONGEST`.
    past = checktimes.runs()
    def weight(n):
        usual = checktimes.usual(past.get(n, []))
        return -usual if usual is not None else LONGEST.index(n) if n in LONGEST else len(LONGEST)
    def args(n, part, more=()):
        tail = [*(["--exact", *part] if part else []), *more, *ONE_A_TEST.get(n, [])]
        return [*(a for t in TARGETS_OF[n] for a in ("--test", t)), *(["--", *tail] if tail else [])]
    # (weight, module, cargo's arguments after `test`)
    jobs = [(weight(n), n, args(n, part)) for n in wanted if n not in ALONE and tests[n]
            for part in shards(n, tests[n])]
    # `units` among the files: every library's and binary's own unit tests (what a change to a
    # library's insides, such as mr-core's compiler, is first checked by).
    if not files or "units" in files:
        jobs += [(weight("bins"), "bins", ["--lib", "--bins"])]
    if not files:
        jobs += [(weight("doc"), "doc", ["--doc"])]
    jobs.sort(key=lambda j: j[0])
    count = collections.Counter(j[1] for j in jobs)
    # What divides itself runs in every share; the rest is dealt.
    divided = [j for j in jobs if "--exact" in j[2] and set(j[2][j[2].index("--exact") + 1:]) <= DIVIDED]
    every = [j for j in jobs if j not in divided]
    jobs = every[PART[0]::PART[1]] + divided
    def one(job):
        _, module, more = job
        name = module + (f"-part{(every + divided).index(job)}" if count[module] > 1 else "")
        opens = logs / f"opens-{name}.txt"
        opens.unlink(missing_ok=True)
        with heavy(module):
            gpu_room(name)
            began = time.monotonic()
            s, t = cargo(["test", "-q", "--no-fail-fast", *flags, *more], logs / f"test-{name}.log",
                         {"MR_OPENS": str(opens), "MR_CHECK_COUNTS": str(logs),
                          **({"MR_CORES": "0"} if module in UNQUEUED else {})}, checktimes.most(past.get(module, [])))
        # A module far over its usual time is said (scripts/checktimes.py keeps the history).
        # (A part's time is no module's usual time.)
        took_s = time.monotonic() - began
        if count[module] == 1 and module not in SINGLE and (line := checktimes.note(module, took_s, s == 0, t)):
            t += f"\nslow: {line}\n"
        if s != 0 and not re.search(r"test result: FAILED", t):
            # The process died (a signal, a build error; perhaps at exit, its tests passed): count
            # it as one failure. Cargo says the signal.
            sig = ", ".join(sorted(set(re.findall(r"signal: \d+(?:, SIG\w+)?", t))))
            t += f"\ntest result: FAILED. 0 passed; 1 failed; 0 ignored ({name} died{f': {sig}' if sig else ''})\n"
        if many := opened(opens, module):
            s, t = s or 1, t + many
        return s, t

    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        done = list(pool.map(one, jobs))
    for alone, more in ALONE.items():
        if alone in wanted and tests[alone] and PART[0] == 0:
            done.append(one((0, alone, args(alone, tests[alone], more))))
    if (not files or "units" in files) and PART[0] == 0:
        with library_kept():
            done += dylib_examples(flags)
    text = "\n".join(d[1] for d in done)
    (logs / "test.log").write_text(text)
    program_left()
    return max((d[0] for d in done), default=0), text


def lead(t):
    """The node and key a failure's text names first, as `NODE: KEY;` ('' if none):
    a score's key (`NAME vs REFERENCE (placement)`, as references, the guard and fuzz say it),
    a swap's node instance (`FILE: instance `ID` as `NAME``, the node second) or a sampled pipeline's
    seed (`seed N: ...`, the key alone)."""
    found = []
    if m := re.search(r"\b(\w+) vs \w+ \([^)\n]*\)", t):
        found.append((m.start(), f"{m[1]}: {m[0]};"))
    if m := re.search(r'([^\s"]+: node instance `[^`]+`) as `(\w+)`', t):
        found.append((m.start(), f"{m[2]}: {m[1]};"))
    if m := re.search(r"\b(seed \d+):", t):
        found.append((m.start(), f"{m[1]};"))
    return min(found)[1] if found else ""


# What leads a worse score's line, said by the guard past the test harness's capture (mr-core
# guard.rs `WORSE`), that of one whose record is older than its inputs (`OLDER`), that of a corner case answered otherwise than stated (`OTHERWISE`), of a knob
# no code reads (`UNREAD`), and of a feature or knob a node declares and ignores (`IGNORED`).
WORSE = "worse than recorded: "
OLDER = "recorded on other inputs: "
OTHERWISE = "otherwise than stated: "
UNREAD = "declared and never read: "
IGNORED = "declared and ignored: "
TOLD = (WORSE, OLDER, OTHERWISE, UNREAD, IGNORED)


def told_in(t, lead):
    """The scores said in `t` on lines led by `lead`, each once, whole."""
    return list(dict.fromkeys(l.removeprefix(lead) for l in t.splitlines() if l.startswith(lead)))


def say_worse(t):
    """Prints the worse scores said in `t`, those whose record is older than their inputs, those of
    a corner case answered otherwise than stated, and the features and knobs unread or ignored, each kind under its own heading,
    if any: they fail nothing."""
    for lead in TOLD:
        if found := told_in(t, lead):
            print(f"{lead.removesuffix(': ').upper()}, failing nothing: {len(found)}")
            print("  " + "\n  ".join(found))


def tests(name, s, t):
    """Prints a test run's totals and failures; True if it failed."""
    p = f = i = 0
    for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", t):
        p += int(m[1]); f += int(m[2]); i += int(m[3])
    none = bool(files) and p + f == 0
    s = s or int(none)
    print(f"{name}: {'ok' if s == 0 else 'FAILED'} passed={p} failed={f} ignored={i} ({took()})")
    if none:
        print(" no test ran")
    for m in re.finditer(r"\((no test of its own in: .*)\)$", t, re.M):
        print(f" {m[1]}")
    say_worse(t)
    # A failure's captured output up to the next failure or the list of failures: its first
    # lines and, where it is longer, the panic's (a blank line inside it ends nothing).
    for m in re.finditer(r"^---- (\S+) .*?\n(.*?)(?=\n\n---- |\n\nfailures:|\Z)", t, re.M | re.S):
        lines = [l for l in m[2].splitlines() if l.strip()]
        at = next((k for k, l in enumerate(lines) if "panicked at" in l), len(lines))
        shown = lines[:8] if at < 8 else lines[:3] + ["..."] + lines[at:at + 6]
        # What is cut is counted: a list of four keys is otherwise read as the whole list.
        left = len(lines) - (8 if at < 8 else at + 6)
        if left > 0:
            shown.append(f"... {left} more lines of this failure in the log (target/logs/)")
        print(" FAIL", *filter(None, [lead(m[2])]), m[1]); print("  " + "\n  ".join(l[:600] for l in shown))
    for m in re.finditer(r"^devices opened anew: (.*)$", t, re.M):
        print(" OPENS", m[1])
    for m in re.finditer(r"^slow: (.*)$", t, re.M):
        print(" SLOW", m[1])
    for m in re.finditer(r"^test result: FAILED\. 0 passed; 1 failed; 0 ignored \((.*) died(?:: (.*))?\)$", t, re.M):
        print(" DIED", m[1], *([f"({m[2]})"] if m[2] else []))
    if s != 0 and p + f == 0:
        print(t[-3000:])
    # Last, so that whoever keeps the end of this alone still has every one.
    if gone := failed_names(t):
        print(f" {len(gone)} failed: {' '.join(gone)}")
    return s != 0


def failed_names(t):
    """The tests the output `t` of a run lists as failed, each once."""
    lists = re.findall(r"^failures:\n((?:    \S+\n?)+)", t, re.M)
    return list(dict.fromkeys(n for l in lists for n in l.split()))


def compiled(name, s, t):
    """Prints a build's totals and problems; True if it failed or warned."""
    warn = re.findall(r"^\S+:\d+:\d+: warning.*$", t, re.M)
    err = re.findall(r"^\S+:\d+:\d+: error.*$|^error.*$", t, re.M)
    print(f"{name}: {'ok' if s == 0 else 'FAILED'} warnings={len(warn)} errors={len(err)} ({took()})")
    for l in sorted(set(warn + err))[:40]:
        print(l)
    return s != 0 or bool(warn)


def one(names, alone=True, record=False, judged=False):
    """`one NAME...` (see the doc): prints what the test printed and the totals; whether it
    failed, and what the test printed. `alone`: the program built again after, as a test
    run does ([`program_left`]); else, a stage of `node`, of its lines only scores below 100 % and
    verdicts other than equal or new at 100 % printed (`judged`: of the scores the verdicts
    alone). `record`: the scores made their record."""
    import layout
    if unknown := sorted(set(names) - set(layout.nodes())):
        sys.exit(f"no node: {' '.join(unknown)}")
    log = logs / ("test-judged.log" if judged else "test-one.log")
    flags = ["--workspace", "--profile", "verify"]
    s, t = cargo(["test", *flags, *exact("nodes", *names), "--nocapture", *ONE_A_TEST["nodes"]], log, {"MR_CHECK_RECORD": "1"} if record else {})
    # What the tests printed (their scores and verdicts), then the totals and any failure.
    printed = re.search(r"^running \d+ tests?\n(.*?)^test result", t, re.M | re.S)
    text = re.sub(r"^test \S+ \.\.\. (?:ok$\n?)?", "", printed[1].rstrip(), flags=re.M) if printed else t[-3000:]
    # Its worse scores are said under their heading, by `tests`.
    text = "\n".join(l for l in text.splitlines() if not l.startswith(TOLD))
    said = text
    if not alone and printed:
        # Its unstated losses are said last, by `node`.
        lines = [l for l in text.splitlines() if not l.startswith(("unstated loss: ", "scored: "))
                 and not (l.startswith("guard: ") and SCANNED["worse"] in l)]
        plain = re.compile(r": 100\.0000 % |^guard: .*: (equal to the record|no record yet; now [^;]*?(\d+)/\2)(; not fully tested: [^;]*)?$"
                           r"|^cores: |^test \S+ has been running for over|: gives no known answers$"
                           + (r"|^\w+ vs \w+ \(|^\w+: \d+ known answers passed$" if judged else ""))
        shown = [l[:300] for l in lines if not plain.search(l)]
        text = "\n".join(shown + [f"({len(lines) - len(shown)} lines at 100 %, equal or new at 100 %: {log})"])
    print(text)
    failed = tests(f"scores of the {len(names)} judged" if judged else f"one {' '.join(names)}", s, t)
    # Said though it was killed for it.
    if much := says_much(names, PEAKS[log.name]):
        print(much)
    if alone:
        program_left()
    return failed, said


def judged_scored(names):
    """The scores of `names`, which changed nodes judge, against their records (`changed`),
    in one run, none recorded; the exit status: failed where one fails the guard, or one is not scored."""
    failed, said = one(names, alone=False, judged=True)
    scored = {l.removeprefix("scored: ") for l in said.splitlines() if l.startswith("scored: ")}
    missing = [n for n in names if n not in scored]
    # A run that failed before scoring any has said why.
    if missing and (scored or not failed):
        print(f" FAIL {len(missing)} of the {len(names)} judged not scored: {' '.join(missing)}")
    return int(failed or bool(missing))


def recorded(path):
    """A record file's lines as {(key, output): (equal, total)}."""
    out = {}
    for l in path.read_text().splitlines() if path.exists() else []:
        f = l.split("\t")
        if len(f) >= 3 and not l.startswith("#") and (m := re.match(r"(\d+)/(\d+)$", f[2])):
            out[(f[0], f[1])] = (int(m[1]), int(m[2]))
    return out


def panicked(t):
    """The panic of a test run with `--nocapture` (no `----` block holds it): its first lines."""
    if m := re.search(r"^thread '.*?' \(\d+\) panicked at .*?(?=^note: run with|^\S+ --- FAILED|\Z)", t, re.M | re.S):
        lines = [l for l in m[0].splitlines() if l.strip()]
        if said := lead(m[0]):
            print(" FAIL", said)
        print("  " + "\n  ".join(l[:400] for l in lines[:12]) + ("\n  ..." if len(lines) > 12 else ""))


def planted():
    """The binary built again with the `planted` feature, as the tests build the library: its
    records then hold the keys the tests compare (hits state a planted part `mark` there, so
    each technique giving hits has variants a plain build has not). True if it failed."""
    s, t = cargo(["build", "-q", "--workspace", "--profile", "verify", "--features", "mr-parts/planted"],
                 logs / "test-rebuild.log")
    return s != 0 and compiled("rebuild", s, t)


# What the scan of the records counts, by the guard's words for a key (mr-core guard.rs).
SCANNED = {"no record": ": no record yet; ", "worse": ": worse (", "failed": ": failed: ",
           "gone": ": gone: ", "comparing less": ": compares less than recorded (",
           "older": ": the record is older than its inputs ("}


def scanned(text):
    """The binary's judged lines (`multirenderer scores`) as {node: {word: [key]}}, only the
    words of SCANNED: a key's node is its first word (before ` vs `)."""
    out = collections.defaultdict(lambda: collections.defaultdict(list))
    for l in text.splitlines():
        for word, said in SCANNED.items():
            if " vs " in l and said in l and not l.startswith(TOLD):
                key = l.split(said, 1)[0]
                out[key.split(" vs ", 1)[0]][word].append(key)
                break
    return out


def compared(text):
    """How many keys the binary's lines (`multirenderer scores`) judge: each `NODE vs REF
    (PLACEMENT): VERDICT` line, so that no node differing is not read as nothing scanned."""
    return sum(1 for l in text.splitlines() if " vs " in l and "): " in l and not l.startswith(TOLD))


def scan_self_check():
    """The scan's reading on made lines: each word found under its node, nothing else."""
    made = "\n".join([
        "a vs a_ref (scalar): no record yet; now colour 3/4",
        "b vs b_ref (wgsl): equal to the record",
        "b vs b_ref (scalar): worse (fewer equal); recorded colour 4/4; now colour 3/4",
        "c vs c_ref (scalar): gone: c ran and no longer gives this key: record anew; recorded colour 1/1",
        "e vs e_ref (scalar): compares less than recorded (colour: no longer compared); recorded colour 1/1; now -",
        "f vs f_ref (scalar): the record is older than its inputs (colour: 8 elements compared, was 4): record anew; recorded colour 4/4; now colour 8/8",
        WORSE + "b vs b_ref (scalar): worse (fewer equal); recorded colour 4/4; now colour 3/4",
        OTHERWISE + "b vs b_ref (scalar): equal to the record; answers case x otherwise than stated (y): colour 1 wrong",
        "d vs d_ref (scalar): equal to the record; not fully tested: case x (it states no answer)",
        "recorded in records/node-scores",
    ])
    got = {c: dict(w) for c, w in scanned(made).items()}
    want = {"a": {"no record": ["a vs a_ref (scalar)"]},
            "b": {"worse": ["b vs b_ref (scalar)"]}, "c": {"gone": ["c vs c_ref (scalar)"]},
            "e": {"comparing less": ["e vs e_ref (scalar)"]}, "f": {"older": ["f vs f_ref (scalar)"]}}
    counted = compared(made)
    worse = told_in(made, WORSE)
    ok = got == want and counted == 7 and worse == ["b vs b_ref (scalar): worse (fewer equal); recorded colour 4/4; now colour 3/4"]
    print(f"records --self-check: {'ok' if ok else 'FAILED'}")
    if not ok:
        print(f" read {got}, {counted} keys compared, worse {worse}\n wanted {want}, 7, the one of b")
    return int(not ok)


def records_scan():
    """`records` (see the doc); the exit status."""
    with library_kept():
        if planted():
            return 1
        r = subprocess.run([str(ROOT / "target/verify/multirenderer"), "scores"], cwd=ROOT, capture_output=True, text=True)
    (logs / "records-scan.log").write_text(r.stdout + r.stderr)
    found = scanned(r.stdout)
    for c in sorted(found):
        print(f"{c}: " + ", ".join(f"{len(k)} {w}" for w, k in found[c].items()))
    totals = collections.Counter({w: sum(len(f.get(w, [])) for f in found.values()) for w in SCANNED})
    failing = any(w != "worse" for f in found.values() for w in f)
    say_worse(r.stdout)
    print(f"records: {'FAILED' if failing or r.returncode != 0 else 'ok'} keys-compared={compared(r.stdout)} differing-nodes={len(found)} "
          + " ".join(f"{w.replace(' ', '-')}={n}" for w, n in totals.items()) + f" ({took()}; {logs / 'records-scan.log'})")
    if r.returncode != 0 and not failing:
        print("\n".join((r.stdout + r.stderr).splitlines()[-20:]))
    return int(failing or r.returncode != 0)


def node(name, record, gate=False):
    """`node NAME` (see the doc); the exit status. `gate` (from `changed`): one without a
    record gets none from this run and fails it."""
    flags = ["--workspace", "--profile", "verify"]
    import layout
    if name not in (laid := layout.nodes()):
        sys.exit(f"node {name}: no crates/mr-parts/nodes/TYPE/.../{name}.json")
    # Its files: its code, or its directory, and the JSON beside it.
    home = layout.PARTS + "/" + laid[name][2]
    files = [p for p in (ROOT / home).parent.rglob("*") if p.is_file() and (p.with_suffix("") == ROOT / home or ROOT / home in p.parents)]
    # Its unit tests lie in its type's `tests/`.
    units = f"{layout.PARTS}/nodes/{laid[name][0]}/tests/{name}.rs"
    files += [ROOT / units] if (ROOT / units).is_file() else []
    if gate and (left := [f"{p.relative_to(ROOT)}:{n}" for p in files
                          for n, l in enumerate(p.read_text().splitlines(), 1) if "// NEW(" in l]):
        sys.exit(f"node {name}: FAILED: copied places still to be rewritten: {', '.join(left)}")
    stages = []
    began = [time.monotonic()]
    at = [""]

    def begin(label):
        """Before a stage: its expected time said where it passes the threshold (checktimes)."""
        at[0] = label
        began[0] = checktimes.ahead(f"node {name} {label}")

    def stage(failed):
        label = at[0]
        now = time.monotonic()
        stages.append(f"{label} {now - began[0]:.0f} s")
        checktimes.behind(f"node {name} {label}", began[0], not failed)
        if failed:
            print(f"node {name}: FAILED at {label} (stages: {', '.join(stages)})")
            sys.exit(1)

    begin("(0) clippy")
    # (0) Clippy, with the whole run's arguments (one cache for both): a lint in its directory
    # fails; one elsewhere is said (a crate failing before mr-parts would hide its lints).
    s, t = cargo(["clippy", "--workspace", "--all-targets", "--message-format=short", "--", "-D", "warnings"],
                 logs / "clippy-node.log")
    own = (f"{home}/", f"{home}.rs", units)
    lints = sorted(set(re.findall(r"^\S+:\d+:\d+: (?:warning|error).*$", t, re.M)))
    # Cargo gives the path from the workspace's root, or whole (in a worktree): either way.
    mine = [l for l in lints if l.startswith(own) or any(f"/{o}" in l.split(":", 1)[0] for o in own)]
    for l in mine[:40]:
        print(l)
    if s != 0 and not mine:
        print(f"(0) {name}: clippy fails outside its directory ({len(lints)} lines, {logs / 'clippy-node.log'}):"
              " not its finding, but a crate failing before mr-parts hides its lints")
        for l in lints[:5]:
            print(" " + l)
    stage(bool(mine))
    begin("build")
    s, t = cargo(["test", "-q", *flags, "--no-run"], logs / "test-build.log")
    stage(compiled("build", s, t))
    begin("(a) unit tests")
    # (a) Its own unit tests, by their module path in the library's tests.
    s, t = cargo(["test", "-q", *flags, "--lib", "--", laid[name][2].replace("/", "::") + "::"], logs / "test-node-unit.log")
    ran = sum(int(m[1]) + int(m[2]) for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed", t))
    stage(tests(f"(a) {name}: its unit tests", s, t))
    if not ran:
        print(f" {name}: no unit test of its own; none is required, (d) judges it")
    begin("(b) rules")
    env = {"MR_CHECK_NODE": name}
    s, t = cargo(["test", "-q", *flags, *exact("node", "its_directory_keeps_the_naming_rule",
                  "the_library_takes_it"), "--ignored", "--nocapture"], logs / "test-node-rules.log", env)
    failed = tests(f"(b) {name}: binding and metadata rules", s, t)
    # Its knobs, held by the walk over every one the library declares.
    s, t = cargo(["test", "-q", *flags, *exact("knob_ranges", "every_knob_states_its_default_and_what_it_does",
                  "every_knob_states_values_on_its_steps_and_a_walk_it_can_take", "references_state_their_techniques_ranges")],
                 logs / "test-node-knobs.log")
    stage(tests(f"(b) {name}: knobs", s, t) or failed)
    begin("(c) wgsl")
    s, t = cargo(["test", "-q", *flags, *exact("node", "its_wgsl_is_well_formed"), "--ignored"],
                 logs / "test-node-wgsl.log", env)
    stage(tests(f"(c) {name}: its WGSL", s, t))
    begin("(d) one")
    path = ROOT / "records/node-scores" / f"{name}.txt"
    before = recorded(path)
    record = record and not (gate and not before)
    failed, said = one([name], alone=False, record=record)
    stage(failed)
    if record:
        after = recorded(path)
        print(f"(d) {name}: {len(after.keys() - before.keys())} keys recorded anew, {len(after)} in {path.relative_to(ROOT)}")
    # (e) What tests its type alone, linked as another crate links the library, where it has any.
    ty = laid[name][0]
    if layout.linked(ty):
        begin("(e) linked tests")
        s, t = cargo(["test", "-q", *flags, "--test", "parts_tests", "--", f"linked::nodes::{ty}::"],
                     logs / "test-node-linked.log")
        stage(tests(f"(e) {name}: the tests of its type", s, t))
    begin("(f) shipped pipelines")
    s, t = cargo(["test", "-q", *flags, *exact("swaps", "one_node_stands_in_its_place"), "--ignored",
                  "--nocapture"], logs / "test-node-swaps.log", env)
    if m := re.search(r"^one node: .*$", t, re.M):
        print(f"(f) {name}: {m[0].removeprefix('one node: ')}")
    if s:
        panicked(t)
    stage(tests(f"(f) {name}: in the shipped pipelines of its type", s, t))
    begin("(g) sampled pipelines")
    s, t = cargo(["test", "-q", *flags, *exact("sampled", "sampled_pipelines_drawing_one_node"), "--ignored",
                  "--nocapture"], logs / "test-node-sampled.log", env)
    if m := re.search(r"^one node: .*$", t, re.M):
        print(f"(g) {name}: {m[0].removeprefix('one node: ')}")
    if s:
        panicked(t)
    stage(tests(f"(g) {name}: in sampled pipelines", s, t))
    print(f"node {name}: ok (stages: {', '.join(stages)}{'' if record else '; scores not recorded'})")
    if unstated := [l.removeprefix("unstated loss: ") for l in said.splitlines() if l.startswith("unstated loss: ")]:
        print(f"!!! {name}: {len(unstated)} NEW KEYS BELOW 100 % and its JSON states no loss (`loss`):")
        print("!!! " + "\n!!! ".join(unstated))
    if gate and not before and changed.unrecorded(name, said):
        print(f" FAIL node {name} has no record ({path.relative_to(ROOT)}): make it with"
              f" `scripts/check.py node {name}` and commit it")
        return 1
    return 0


def waited(name, run):
    """Runs the wait `name` (`run()` gives its exit status), its expected time said before it
    where that passes the threshold, its time kept after (scripts/checktimes.py)."""
    began = checktimes.ahead(f"check {name}")
    r = run()
    checktimes.behind(f"check {name}", began, not r)
    return r


rc = 0
if what[0] == "one":
    sys.exit(waited(" ".join(what), lambda: int(one(what[1:])[0])))
if what[0] == "node":
    sys.exit(node(what[1], "--no-record" not in what))
if what[0] == "records":
    sys.exit(scan_self_check() if what[1:] else waited("records", records_scan))
def holds_tests(path):
    """Whether the test file `path` is there and is no target's root that only lists others."""
    file = ROOT / path
    root = any(targets == [file.stem] for m, targets in TARGETS_OF.items() if m != file.stem)
    return file.is_file() and not (root and "#[test]" not in file.read_text())


if what[0] == "changed":
    import changed
    import contract
    import layout
    a = changed_args
    if a == ["--self-check"]:
        sys.exit(changed.self_check())
    fallback = a[a.index("--else") + 1:] if "--else" in a else None
    a = a[:a.index("--else")] if "--else" in a else a
    record = "--no-record" not in a
    a = [x for x in a if x != "--no-record"]
    if len(a) > 1 or a and a[0].startswith("-") or fallback == []:
        sys.exit("changed: [BASE] [--no-record] [--else ARG...], or --self-check")
    kind, chosen, names, judged, why = changed.choose(
        changed.paths(ROOT, a[0] if a else None),
        layout.nodes().__contains__,
        lambda n: changed.named_by(ROOT, n), lambda n: changed.judged_by(ROOT, n),
        *([fallback] if fallback else []), there=holds_tests, holding=contract.holding,
        **changed.new_types(ROOT, a[0] if a else None))
    if kind == "none":
        sys.exit(print(f"changed: nothing to gate ({why})"))
    gates = [" ".join(chosen), f"node {' '.join(names)}" if names else "",
             f"the scores of {' '.join(judged)}, judged by what changed" if judged else ""]
    print(f"changed: {' and '.join(filter(None, gates))} ({why})")
    if names and max(node(n, record, gate=True) for n in names):
        sys.exit(1)
    if judged and waited(f"scores of {len(judged)} judged", lambda: judged_scored(judged)):
        sys.exit(1)
    if kind == "node":
        sys.exit(0)
    release()
    os.execv(sys.executable, [sys.executable, __file__, *chosen])


def windows_checks():
    """The Windows cross-checks of `TARGETS`: [(target, status, text)]."""
    return [(target, *cargo(["check", "--workspace", "--all-targets", "--message-format=short", "--target", target],
                            logs / f"check-{target}.log")) for target in TARGETS]


# The Windows checks begun while clippy runs, where `BESIDE_GB` of memory is available then
# (they and clippy write apart, each its own target's directory): the step `windows` takes
# their results.
beside = {}


CHOOSING = [["check.py", "changed", "--self-check"], ["check.py", "ends", "--self-check"], ["new_node.py", "--self-check"], ["contract.py", "--self-check"], ["layout.py", "--self-check"]]
# What a new node's skeleton is made by: where a change touches one, a skeleton of each node type is built.
SKELETONS = {"scripts/new_node.py", "scripts/skeleton.py", "crates/mr-macros/src/lib.rs", "crates/mr-parts/src/formed.rs",
             "crates/mr-parts/src/held.rs", "crates/mr-core/src/pipeline/typed.rs", "crates/mr-core/src/model/role.rs"}


def skeletons_touched():
    """Whether what changed since the merge base with origin/main touches [`SKELETONS`]; so too where that
    cannot be told (a checkout without it)."""
    import changed
    try:
        return bool(SKELETONS & set(changed.paths(ROOT, None)))
    except subprocess.CalledProcessError:
        return True


def step(w):
    """One step of the run; its exit status (0 passed)."""
    rc = 0
    if w == "clippy" and "windows" in what and available_gb() >= BESIDE_GB:
        beside["windows"] = concurrent.futures.ThreadPoolExecutor(1).submit(windows_checks)
    if w in ("spec", "layout"):
        # With the constitution's lint, the scripts that say what a change must meet, over made cases.
        built = [["new_node.py", "--self-check", "build"]] if w == "spec" and skeletons_touched() else []
        for call in [[f"{w}.py"], *(CHOOSING if w == "spec" else []), *built]:
            rc |= subprocess.run([sys.executable, str(ROOT / "scripts" / call[0]), *call[1:]], cwd=ROOT).returncode != 0
    elif w == "build":
        s, t = cargo(["build", "--workspace", "--all-targets", "--profile", "verify", "--message-format=short"], logs / "build-verify.log")
        rc |= compiled("build verify", s, t)
    elif w == "release":
        s, t = cargo(["build", *PROGRAM, "--release", "--message-format=short"], logs / "build-release.log")
        rc |= compiled("build release", s, t)
    elif w == "clippy":
        s, t = cargo(["clippy", "--workspace", "--all-targets", "--message-format=short", "--", "-D", "warnings"], logs / "clippy.log")
        rc |= compiled("clippy", s, t)
        # The program alone: beside the tests, the library holds the parts planted for them, so a
        # crate of the program naming one passes above and fails only as shipped.
        s, t = cargo(["clippy", *PROGRAM, "--message-format=short", "--", "-D", "warnings"], logs / "clippy-program.log")
        rc |= compiled("clippy of the program", s, t)
    elif w == "test":
        s, t = run_tests(list(dict.fromkeys(modules)))
        rc |= tests("tests" + (f" {' '.join(files)}" if files else ""), s, t)
    elif w == "windows":
        for target, s, t in beside.pop("windows").result() if "windows" in beside else windows_checks():
            rc |= compiled(f"check {target}", s, t)
    else:
        print(f"unknown: {w}")
        rc = 2
    return rc


def tree():
    """The committed tree the checkout stands on, '' where a file differs from it."""
    git = lambda *a: subprocess.run(["git", *a], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    return "" if git("status", "--porcelain") else git("rev-parse", "HEAD^{tree}")


stood = tree()
for w in what:
    # A test run of named files is its own wait, by the names in the order given.
    rc |= waited(" ".join([w, *files]) if w == "test" else w, lambda: step(w)) if w in STEPS else step(w)
# What passed, by the tree it passed on (unchanged from start to end): who asks for the same
# check of the same tree again need not run it (a line: tree, steps, test files).
if not rc and stood and stood == tree() and PART[1] == 1:
    with open(logs / "passed.tsv", "a") as f:
        f.write(f"{stood}\t{' '.join(what)}\t{' '.join(files)}\n")
sys.exit(rc)
