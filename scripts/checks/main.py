"""The full check (scripts/check.sh) and the check of a change
(scripts/check-changed.sh): what the steps are and what waits for what."""

import argparse
import atexit
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

import affected
import run
import rust_tests

ROOT = run.ROOT
HERE = Path(__file__).resolve().parent
# The image tools' packages (ADRs 0120, 0135, 0195, 0203), pinned.
PYTHON_PACKAGES = ("pillow==12.3.0", "numpy==2.2.6", "soundfile==0.14.0")
# Those NumPy 2.2.6 is built for; with another, uv would compile it.
PYTHON_VERSIONS = ">=3.11,<3.14"
WASM = "wasm32-unknown-unknown"


def logs():
    return Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "check"


def programs():
    """Where the test programs are listed as they are built."""
    return logs().parent / "check-test-programs.jsonl"


def database():
    """Starts a throwaway PostgreSQL (ADR 0055) and gives its container's
    name; none if ARENA_TEST_DATABASE_URL names one already. It keeps
    nothing: no disk, no waiting for one."""
    if os.environ.get("ARENA_TEST_DATABASE_URL"):
        return None
    if not shutil.which("docker") or subprocess.run(["docker", "info"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode:
        sys.exit("check: account tests need PostgreSQL: set ARENA_TEST_DATABASE_URL or start Docker")
    name = f"arena-check-postgres-{os.getpid()}"
    atexit.register(subprocess.run, ["docker", "rm", "-f", name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    subprocess.run(["docker", "run", "-d", "--rm", "--name", name, "-e", "POSTGRES_PASSWORD=arena-check", "-p", "127.0.0.1::5432",
                    "--tmpfs", "/var/lib/postgresql", "postgres:19.0-alpine",
                    "-c", "fsync=off", "-c", "synchronous_commit=off", "-c", "full_page_writes=off", "-c", "max_connections=300"],
                   check=True, stdout=subprocess.DEVNULL)
    port = subprocess.run(["docker", "port", name, "5432/tcp"], check=True, capture_output=True, text=True).stdout.splitlines()[0].rsplit(":", 1)[1]
    os.environ["ARENA_TEST_DATABASE_URL"] = f"postgres://postgres:arena-check@127.0.0.1:{port}/postgres"
    return name


def steps(choice=None, wasm=False, container=None):
    """The steps of the full check, or of those `choice` picked."""
    python, node = sys.executable, "node"
    all_of = choice is None
    built = str(programs())
    out = []

    def step(name, command, after=(), nice=5, **env):
        out.append(run.Step(name, command, tuple(after), env, nice))

    if all_of or choice.rust_format:
        step("rust format", ["cargo", "fmt", "--all", "--", "--check"])
    crates = None if all_of else [name for name in rust_tests.CRATES if name in choice.crates]
    before = []
    if all_of or crates:
        if container:
            # Over TCP, so the image's init-time server (socket only) does
            # not count.
            step("database", ["sh", "-c", f"for _ in $(seq 120); do docker exec {container} pg_isready -U postgres -h 127.0.0.1 -q && exit 0; sleep 0.5; done; exit 1"])
        step("rust test build", [python, str(HERE / "rust_tests.py"), "build", built], nice=0)
        step("rust tests", [python, str(HERE / "rust_tests.py"), "run", built, *(crates or ())], ["database"] * bool(container), nice=0)
        # Cargo works on one of these at a time, and first in line for the
        # processor: most else waits for them. The tests run meanwhile.
        before = ["rust test build"]
    if all_of or choice.crates:
        # All crates in one command whatever changed: Cargo skips the rest,
        # and would build shared dependencies again for a smaller choice.
        step("clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"], before, nice=0)
        if all_of or "arena-world" in choice.crates:
            # The optional Pyroscope agent (ADR 0054) is built into the Docker image.
            step("clippy with profiling", ["cargo", "clippy", "-p", "arena-world", "--all-targets", "--features", "profiling", "--locked", "--", "-D", "warnings"], before, nice=0)
        if (all_of or crates) and rust_tests.examples():
            # None today: this would build the crates again to run nothing.
            step("rust doc tests", ["cargo", "test", "--doc", "--locked", *rust_tests.PACKAGES], before)
        if wasm and (all_of or {"arena-client", "arena-web"} & set(choice.crates)):
            client = ["cargo", "clippy", "-p", "arena-client", "-p", "arena-web", "--target", WASM, "--locked"]
            step("clippy webgl2", [*client, "--", "-D", "warnings"], before, nice=0)
            step("clippy webgpu", [*client, "--no-default-features", "--features", "webgpu", "--", "-D", "warnings"], before, nice=0,
                 CARGO_TARGET_DIR=str(logs().parent / "webgpu"))
    if all_of or choice.python:
        command = [python, str(HERE / "python_tests.py"), *(() if all_of else sorted(choice.python))]
        if shutil.which("uv"):
            command = ["uv", "run", "--quiet", "--no-project", "--python", PYTHON_VERSIONS, *(word for package in PYTHON_PACKAGES for word in ("--with", package)), "python", *command[1:]]
        step("python tests", command)
    generated = {
        # The hub town plan the rules compile in matches its sources (ADR 0081).
        "town plan": [python, "scripts/hub/build_town_plan.py", "--check"],
        # Hub models refer to shared textures, every one present and used.
        "shared textures": [python, "scripts/hub/share_textures.py", "--check"],
        "palette": [node, "scripts/palette.mjs", "--check"],
    }
    assert set(generated) == set(affected.GENERATED)
    for name, command in generated.items():
        if all_of or name in choice.generated:
            step(name, command)
    if all_of or choice.web:
        step("javascript syntax", [node, "--check", "web/input.js"])
        step("web types", ["npm", "run", "--silent", "typecheck"])
        step("web lint", ["npm", "run", "--silent", "lint"])
        step("web format", ["npm", "run", "--silent", "format:check"])
    if all_of or choice.node:
        step("node tests", ["npm", "run", "--silent", "test:input"] if all_of else [node, "--test", *sorted(choice.node)])
    if all_of or choice.vitest:
        step("web tests", ["npm", "run", "--silent", "test:web", *(() if all_of else ["--", *sorted(choice.vitest)])])
    return out


def changed_files(base):
    """The files that differ from where this work left `base`, uncommitted
    and untracked ones too; a renamed file counts under both names."""
    def git(*words):
        return subprocess.run(["git", *words], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    since = git("merge-base", base, "HEAD").strip()
    names = git("diff", "--name-only", "--no-renames", "-z", since) + git("ls-files", "--others", "--exclude-standard", "-z")
    return sorted(set(filter(None, names.split("\0"))))


def explain(choice, changed, base):
    """What will run and what will not, and why, for the reader."""
    print(f"{len(changed)} changed files since {base}")
    if choice.everything:
        print(f"Everything runs: {choice.everything}")
        return

    def part(name, chosen, of):
        if not chosen:
            print(f"  skipped  {name}: no changed file is read by {'them' if of else 'it'}")
            return
        reasons = {}
        for what, why in chosen.items():
            reasons.setdefault(why, []).append(what)
        print(f"  runs     {name}" + (f" ({len(chosen)} of {of})" if of else ""))
        for why, what in list(reasons.items())[:6]:
            names = ", ".join(Path(one).name for one in what[:4]) + (f" and {len(what) - 4} more" if len(what) > 4 else "")
            print(f"             {names}: {why}")
        if len(reasons) > 6:
            print(f"             and for {len(reasons) - 6} more files")

    def count(pattern):
        return len(list(ROOT.glob(pattern)))

    part("Rust crates (tests and Clippy)", choice.crates, count("crates/*/Cargo.toml"))
    part("Rust format", {"cargo fmt": choice.rust_format} if choice.rust_format else {}, 0)
    part("web types, lint and format", {"web": choice.web} if choice.web else {}, 0)
    part("web tests (Vitest files)", choice.vitest, count("tests/domain/**/*.test.ts") + count("tests/ui/**/*.test.tsx"))
    part("Node tests", choice.node, count("tests/unit/*.test.mjs"))
    part("Python tests", choice.python, count("tests/unit/test_*.py"))
    part("generated files", choice.generated, len(affected.GENERATED))
    for path in choice.unread[:10]:
        print(f"  no check reads {path}")
    if len(choice.unread) > 10:
        print(f"  no check reads {len(choice.unread) - 10} more files")
    if "arena-proclab" in choice.crates:
        print("  note     arena-proclab has Clippy only, here and in the full check")


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--changed", action="store_true", help=argparse.SUPPRESS)
    options.add_argument("--base", default="origin/main", help="with check-changed.sh: compare with this commit or branch (origin/main)")
    options.add_argument("--list", action="store_true", help="say what would run and stop")
    options.add_argument("--wasm", action="store_true", help="also Clippy of the browser client, WebGL2 and WebGPU (docs/BROWSER.md)")
    options = options.parse_args()
    began = time.monotonic()
    choice = None
    if options.changed:
        metadata = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"], cwd=ROOT, check=True, capture_output=True, text=True).stdout)
        changed = changed_files(options.base)
        choice = affected.choose(ROOT, changed, affected.crates_of(metadata, ROOT))
        explain(choice, changed, options.base)
    needs_database = choice is None or any(name in choice.crates for name in ("arena-world", "arena-bot"))
    container = database() if needs_database and not options.list else None
    todo = steps(choice, options.wasm, container)
    if not any(step.name == "rust doc tests" for step in todo):
        print("no doc tests: no doc comment of a tested crate has an example")
    if options.list:
        for step in todo:
            print(f"{step.name}: {' '.join(step.command)}")
        return 0
    # The list of an earlier check names older programs.
    programs().unlink(missing_ok=True)
    programs().parent.mkdir(parents=True, exist_ok=True)
    results = run.run(todo, logs())
    failed = [result for result in results if result.state != "ok"]
    print()
    # What a step skipped is said again, where it is seen.
    for name in ("python-tests", "rust-tests"):
        log = logs() / f"{name}.log"
        for line in log.read_text(errors="replace").splitlines() if log.exists() else ():
            if line.strip().lower().startswith("skipped"):
                print(f"{name.replace('-', ' ')}: {line.strip()}")
    for result in failed:
        print(f"{result.state}: {result.name} ({result.why})")
    print(f"{len(results) - len(failed)} of {len(results)} steps passed in {time.monotonic() - began:.0f} s; logs in {logs()}")
    if options.changed:
        print("This is for while you work: run scripts/check.sh before a merge.")
    return 1 if failed else 0


if __name__ == "__main__":
    # So that a kill still stops the steps and the database.
    signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
