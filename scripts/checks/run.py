"""Runs the repository's checks side by side (scripts/check.sh and
scripts/check-changed.sh). Each step writes its own log; a failed step's log
is printed whole, and any failed step makes the exit code 1. Python's standard
library only: the full check has no other tools to install."""

import os
import shutil
import signal
import subprocess
import sys
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


@dataclass
class Step:
    name: str
    command: list
    # Steps that must have passed before this one starts.
    after: tuple = ()
    env: dict = field(default_factory=dict)
    # How far it stands back for others that want the processor (nice).
    nice: int = 5


@dataclass
class Result:
    name: str
    state: str  # "ok", "FAILED" or "not run"
    seconds: float = 0.0
    why: str = ""


def apart(nice):
    """In the new process: a group of its own, so a stop reaches all it
    starts, but in this session: Linux weighs `nice` only within one."""
    os.setpgrp()
    os.nice(nice)


def run(steps, logs, jobs=None, say=print):
    """Runs `steps`, each as soon as those it waits for have passed, at most
    `jobs` at once. Returns a Result for every step, in the order given."""
    names = [step.name for step in steps]
    assert len(set(names)) == len(names), "two steps share a name"
    for step in steps:
        for before in step.after:
            assert before in names[: names.index(step.name)], f"{step.name} waits for {before}, which is not before it"
    logs = Path(logs)
    shutil.rmtree(logs, ignore_errors=True)
    logs.mkdir(parents=True)
    results, running, waiting = {}, {}, list(steps)
    changed = threading.Condition()
    jobs = jobs or len(steps) or 1

    def one(step):
        log = logs / f"{step.name.replace(' ', '-')}.log"
        began = time.monotonic()
        why = ""
        with log.open("wb") as out:
            try:
                process = subprocess.Popen(step.command, cwd=ROOT, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                           env={**os.environ, **step.env}, preexec_fn=lambda: apart(step.nice))
                with changed:
                    running[step.name] = process
                code = process.wait()
            except OSError as error:
                code, why = 1, str(error)
        with changed:
            running.pop(step.name, None)
            why = why or (f"exit code {code}" if code else "")
            result = results[step.name] = Result(step.name, "FAILED" if code else "ok", time.monotonic() - began, why)
            if code:
                text = log.read_text(errors="replace")
                say(f"\n===== {step.name} FAILED ({why}): {' '.join(map(str, step.command))}\n{text}===== end of {step.name}\n")
            else:
                say(f"ok      {result.seconds:6.1f} s  {step.name}")
            changed.notify_all()

    started = 0
    try:
        with changed:
            while waiting or started > len([r for r in results.values() if r.state != "not run"]):
                for step in list(waiting):
                    broken = [b for b in step.after if b in results and results[b].state != "ok"]
                    if broken:
                        waiting.remove(step)
                        results[step.name] = Result(step.name, "not run", 0.0, f"{broken[0]} did not pass")
                        say(f"not run          {step.name}: {broken[0]} did not pass")
                    elif all(b in results for b in step.after) and started - len([r for r in results.values() if r.state != "not run"]) < jobs:
                        waiting.remove(step)
                        started += 1
                        threading.Thread(target=one, args=(step,), daemon=True).start()
                if waiting or started > len([r for r in results.values() if r.state != "not run"]):
                    changed.wait(1.0)
    except KeyboardInterrupt:
        for process in list(running.values()):
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
        raise
    return [results[name] for name in names]
