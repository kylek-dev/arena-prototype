"""Builds the Rust test programs, and runs each as soon as it is built.

    python3 scripts/checks/rust_tests.py build LIST
    python3 scripts/checks/rust_tests.py run LIST [CRATE...]

`build` is one `cargo test --no-run` of every tested crate: asked for in one
command, Cargo settles the features of shared dependencies once and compiles
nothing twice (`--tests`: nor the client a second time, as a library). It adds each program to LIST when it is done. `run`, started
beside it, runs what LIST names the way `cargo test` does (in the crate's
folder, with its variables), but side by side and while others still compile.
It needs no Cargo lock, so Clippy may work once the build is over. The programs keep
their own threads, so what tests of one crate share is still made once.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# Left out: arena-proclab, a lab that is not shipped (Clippy still reads it).
CRATES = ("arena-sim", "arena-protocol", "arena-world", "arena-bot", "arena-headless", "arena-textures", "arena-map", "arena-palette", "arena-client")
# Their tests hold servers and clients to real deadlines, and mostly wait: the
# others, which only compute and fill every processor, stand back for all else.
TIMED = ("arena-world", "arena-bot")
PACKAGES = [word for crate in CRATES for word in ("-p", crate)]


def examples(root=ROOT):
    """The places of examples in doc comments, which `cargo test --doc` would
    run: a fenced block, or one set in by four spaces after an empty line.
    Text that only might be one counts."""
    found = []
    for crate in CRATES:
        for source in sorted((Path(root) / "crates" / crate / "src").rglob("*.rs")):
            before = None
            for number, line in enumerate(source.read_text(errors="replace").splitlines(), 1):
                if re.search(r"\bdoc\s*=\s*(?:include_str|concat)", line):
                    found.append(f"{source}:{number}")
                comment = re.match(r"\s*(?://[/!]|/\*[*!]|\*(?!/))(.*)", line)
                text = comment[1] if comment else None
                if text is not None and (re.search(r"(?:```|~~~)(?!\s*(?:text|ignore)\b)", text) or
                                         re.match(r" {5,}\S", text) and before is not None and not before.strip()):
                    found.append(f"{source}:{number}")
                before = text
    return found


def build(target):
    cargo = subprocess.Popen(["cargo", "test", "--no-run", "--tests", "--locked", *PACKAGES, "--message-format=json-render-diagnostics"],
                             cwd=ROOT, stdout=subprocess.PIPE, text=True)
    built = []
    with open(target, "w") as listed:
        def tell(what):
            listed.write(json.dumps(what) + "\n")
            listed.flush()

        tell({"builder": os.getpid()})
        for line in cargo.stdout:
            message = json.loads(line)
            if message.get("reason") == "compiler-artifact" and message["profile"]["test"] and message["executable"]:
                folder = Path(message["manifest_path"]).parent
                built.append(folder.name)
                tell({"crate": folder.name, "folder": str(folder), "program": message["executable"], "source": os.path.relpath(message["target"]["src_path"], folder)})
        code = cargo.wait()
        missing = sorted(set(CRATES) - set(built))
        if not code and missing:
            code = 1
            print(f"no test program was built for {', '.join(missing)}")
        tell({"end": code})
    print(f"{len(built)} test programs")
    return code


def alive(process):
    try:
        os.kill(process, 0)
    except ProcessLookupError:
        return False
    return True


def programs_of(source, patience=60):
    """Each program of LIST as it is added; at the end the build's exit code,
    or 1 if the build is gone without a word."""
    began = time.monotonic()
    while not Path(source).exists():
        if time.monotonic() - began > patience:
            yield 1
            return
        time.sleep(0.05)
    with open(source) as listed:
        line, builder = "", None
        while True:
            there = builder is None or alive(builder)
            line += listed.readline()
            if not line.endswith("\n"):
                if not there:
                    yield 1
                    return
                time.sleep(0.05)
                continue
            told, line = json.loads(line), ""
            if "builder" in told:
                builder = told["builder"]
            elif "end" in told:
                yield told["end"]
                return
            else:
                yield told


def variables(folder):
    """What Cargo sets for a test that asks while it runs."""
    return {"CARGO_MANIFEST_DIR": folder, "CARGO_PKG_NAME": Path(folder).name}


def start(program):
    began = time.monotonic()
    done = subprocess.run([program["program"]], cwd=program["folder"], text=True, errors="replace", stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env={**os.environ, **variables(program["folder"])},
                          preexec_fn=None if program["crate"] in TIMED else lambda: os.nice(19))
    return program, done, time.monotonic() - began


def report(program, done, seconds):
    """Prints how a program ended; (passed, ignored), or None if it failed."""
    name = f"{program['crate']} {program['source']}"
    result = re.search(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", done.stdout, re.M)
    if done.returncode or not result:
        print(f"\nFAILED {name} ({seconds:.1f} s, exit code {done.returncode})\n{done.stdout}", flush=True)
        return None
    print(f"ok {seconds:6.1f} s  {name}: {result[1]} passed" + (f", {result[3]} ignored" if result[3] != "0" else ""), flush=True)
    # A test that gives up for want of a database says so.
    for line in sorted(set(re.findall(r"^skipped: .*$", done.stdout, re.M))):
        print(f"   {line}")
    return int(result[1]), int(result[3])


def run(source, crates):
    failed, counts, pending = [], [], {}
    lock = threading.Lock()

    # Every test's own line, for whoever wants to look: beside LIST.
    kept = Path(source).with_suffix("")
    shutil.rmtree(kept, ignore_errors=True)
    kept.mkdir(parents=True)

    def one(program):
        ended = start(program)
        (kept / re.sub(r"\W+", "-", f"{program['crate']} {program['source']}.log")).write_text(ended[1].stdout)
        with lock:
            count = report(*ended)
            if count:
                counts.append(count)
            else:
                failed.append(f"{program['crate']} {program['source']}")

    # Each has a thread per processor; the short ones end while the long run.
    built = 1
    with ThreadPoolExecutor(64) as pool:
        for program in programs_of(source):
            if isinstance(program, int):
                built = program
            elif not crates or program["crate"] in crates:
                pending[program["program"]] = pool.submit(one, program)
    for future in pending.values():
        future.result()
    print(f"{sum(c[0] for c in counts)} passed, {sum(c[1] for c in counts)} ignored in {len(pending)} programs" + (f"; FAILED: {', '.join(failed)}" if failed else ""))
    if built:
        print("the build failed: not every test program ran")
    return 1 if failed or built or not pending else 0


if __name__ == "__main__":
    sys.exit(build(sys.argv[2]) if sys.argv[1] == "build" else run(sys.argv[2], sys.argv[3:]))
