"""A run of check.py leaves no process it started, however it ends: a test once stood for 15
hours after its check was killed.

[`keep`] forks a keeper, in a session of its own so that what ends the run's group passes it by.
The run holds the only writing end of a pipe to it: the kernel closes that end however the run
goes, by itself, by any signal, SIGKILL among them. The keeper ends the run too where its caller
ends first (not where the run ignores SIGHUP: `nohup` leaves it to outlive its shell). It then
kills every process carrying the run's mark, `MR_RUNS` in its environment, which whatever the
run starts inherits, reparented or in a session of its own. Linux only (/proc).

  scripts/check.py ends --self-check    planted processes that outlive a run, ended each way
"""
import atexit
import os
import pathlib
import select
import signal
import subprocess
import sys
import tempfile
import time

MARK = "MR_RUNS"


def marked(mark, but):
    """The processes, `but` aside, whose environment names the run `mark`: an outer run's mark
    stands before it, an inner one's after."""
    for at in pathlib.Path("/proc").glob("[0-9]*"):
        try:
            said = (at / "environ").read_bytes().split(b"\0")
        except OSError:
            continue  # gone meanwhile, or another user's
        runs = next((v.split(b"=", 1)[1] for v in said if v.startswith(f"{MARK}=".encode())), b"")
        if int(at.name) not in but and mark.encode() in runs.split(b":"):
            yield int(at.name)


def kill(pid):
    try:
        os.kill(pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def keeper(read, run, caller, mark):
    """Waits for the run or its caller to end, then ends what the run started."""
    held = [read] if caller is None else [read, caller]
    if read not in select.select(held, [], [])[0]:
        kill(run)
        select.select([read], [], [])
    # Again while any is found: one may start another as it is looked for. Not for ever, where
    # one cannot be killed. `run` is left out: it lives on where it executed itself anew.
    until = time.monotonic() + 10
    while (left := list(marked(mark, {run, os.getpid()}))) and time.monotonic() < until:
        for pid in left:
            kill(pid)
        time.sleep(0.02)


def keep():
    """From here on whatever this run starts ends with it. Returns what ends that now, for a run
    about to execute itself anew; a run that ends by itself does it as it exits."""
    if sys.platform != "linux":
        return lambda: None
    run, parent = os.getpid(), os.getppid()
    mark = f"{run}.{time.monotonic_ns()}"
    detached = signal.getsignal(signal.SIGHUP) == signal.SIG_IGN
    caller = os.pidfd_open(parent) if parent > 1 and not detached else None
    read, write = os.pipe()
    sys.stdout.flush()
    child = os.fork()
    if not child:
        try:
            os.setsid()
            # Nothing of the run's or its caller's stays open here: who reads the run's output to
            # its end would wait for this process too.
            null = os.open(os.devnull, os.O_RDWR)
            for fd in (0, 1, 2):
                os.dup2(null, fd)
            last = 3
            for fd in sorted(fd for fd in (read, caller) if fd is not None):
                os.closerange(last, fd)
                last = fd + 1
            os.closerange(last, os.sysconf("SC_OPEN_MAX"))
            keeper(read, run, caller, mark)
        finally:
            os._exit(0)
    os.close(read)
    if caller is not None:
        os.close(caller)
    os.environ[MARK] = ":".join(filter(None, [os.environ.get(MARK), mark]))
    # An interrupt ends the run at once, as other signals do: as an exception it would first wait
    # for the threads that wait for the tests.
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    ended = []
    def end():
        if not ended and os.getpid() == run:
            ended.append(True)
            os.close(write)
            os.waitpid(child, 0)
    atexit.register(end)
    return end


def plant(file, how):
    """In a run kept: a process in a session of its own whose parent has left it, as a test
    process whose cargo died, its number and the run's written to `file`."""
    subprocess.run(["sh", "-c", f"setsid sleep 60 >/dev/null 2>&1 & echo {os.getpid()} $! > '{file}.new'"],
                   check=True)
    os.rename(f"{file}.new", file)
    if how != "ends":
        time.sleep(60)
    return 0


def alive(pid):
    try:
        stat = pathlib.Path(f"/proc/{pid}/stat").read_text()
    except OSError:
        return False
    return stat[stat.rindex(")") + 2] != "Z"


def soon(holds, most=10.0):
    until = time.monotonic() + most
    while not (found := holds()) and time.monotonic() < until:
        time.sleep(0.02)
    return found


def self_check(check):
    """A planted run of `check` ends by itself, by each signal and as its caller dies: nothing it
    started is left, nor, its caller dead, the run."""
    if sys.platform != "linux":
        return 0
    bad = []
    hup = lambda: signal.signal(signal.SIGHUP, signal.SIG_DFL)  # the check itself may be detached
    with tempfile.TemporaryDirectory() as dir:
        for how in ("ends", "SIGTERM", "SIGINT", "SIGKILL", "caller"):
            file = pathlib.Path(dir) / how
            command = [sys.executable, str(check), "ends", "--plant", str(file), how]
            if how == "caller":
                code = f"import subprocess, time; subprocess.Popen({command!r}); time.sleep(60)"
                command = [sys.executable, "-c", code]
            p = subprocess.Popen(command, preexec_fn=hup, stdout=subprocess.DEVNULL)
            if not soon(file.exists, 30):
                bad.append(f"{how}: nothing was planted")
                p.kill()
                p.wait()
                continue
            run, planted = map(int, file.read_text().split())
            if how.startswith("SIG"):
                p.send_signal(getattr(signal, how))
            elif how == "caller":
                p.kill()
            p.wait()
            for what, pid in (("the run", run), ("a process it started", planted)):
                if not soon(lambda: not alive(pid)):
                    bad.append(f"{how}: {what} is left")
                    kill(pid)
    print(f"ends --self-check: {'ok' if not bad else 'FAILED: ' + '; '.join(bad)}")
    return int(bool(bad))


def main(args, check):
    if args == ["--self-check"]:
        return self_check(check)
    if len(args) == 3 and args[0] == "--plant":
        return plant(args[1], args[2])
    sys.exit("ends: --self-check")
