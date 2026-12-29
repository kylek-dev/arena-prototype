"""How scripts/check.sh runs its steps, and what scripts/check-changed.sh
chooses for a change: on a small made-up repository, then on this one."""

import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/checks"))
import affected  # noqa: E402
import main  # noqa: E402
import run  # noqa: E402
import rust_tests  # noqa: E402

FILES = {
    "Cargo.toml": "", "Cargo.lock": "", "package.json": "{}", "docs/GAME.md": "", "docs/classes/alpha.md": "",
    "crates/rules/Cargo.toml": "", "crates/rules/src/lib.rs": 'const D: &str = include_str!("../../../assets/data/combat.toml");',
    "crates/rules/src/data_tests.rs": 'const D: &str = include_str!("../../../docs/classes/alpha.md");',
    "crates/rules/tests/tables.rs": 'fn t() { read(root().join("web/src/generated/spells.js")); }',
    "crates/server/src/lib.rs": 'const N: &str = include_str!("names.txt");', "crates/server/src/names.txt": "",
    "crates/server/src/page.html": "",
    "crates/client/src/lib.rs": 'fn a() { let m = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models"); }\nconst S: &str = include_str!("../../server/src/names.txt");',
    "crates/client/src/water.wesl": "", "crates/lab/src/main.rs": "",
    "assets/data/combat.toml": "", "assets/models/a.glb": "", "assets/icons/x-128.webp": "", "assets/icons/x-256.webp": "", "assets/odd.bin": "",
    "scripts/hub/build_town_plan.py": 'TOWN = ROOT / "assets/town.json"\nimport helper', "scripts/hub/helper.py": "", "assets/town.json": "",
    "scripts/hub/share_textures.py": "", "scripts/palette.mjs": 'const source = "docs/palette.json";', "docs/palette.json": "", "scripts/lonely.py": "",
    "scripts/check.sh": "",
    "web/index.html": "", "web/src/a.ts": 'import { b } from "./b";\nimport "./a.css";', "web/src/a.css": "", "web/src/b.ts": "// see `scripts/hub/build_town_plan.py`",
    "web/src/icons.ts": 'const FILES = import.meta.glob("../../assets/icons/*.webp");', "web/src/generated/spells.js": "", "web/src/unused.ts": "",
    "tests/domain/a.test.ts": 'import { a } from "../../web/src/a";', "tests/domain/icons.test.ts": 'import "../../web/src/icons";',
    "tests/ui/raw.test.tsx": 'import rust from "../../crates/client/src/lib.rs?raw";',
    "tests/unit/page.test.mjs": "readFileSync(new URL('../../web/index.html', import.meta.url));",
    "tests/unit/test_plan.py": 'sys.path.insert(0, str(ROOT / "scripts" / "hub"))\nimport build_town_plan', "tests/unit/test_other.py": "",
}
CRATES = [affected.Crate("rules", "crates/rules"), affected.Crate("server", "crates/server", {"rules"}),
          affected.Crate("client", "crates/client", {"rules"}), affected.Crate("lab", "crates/lab", {"client"})]


class Choosing(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory(prefix="arena-checks-")
        cls.addClassCleanup(cls.folder.cleanup)
        for path, text in FILES.items():
            file = Path(cls.folder.name) / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text)

    def pick(self, *changed):
        return affected.choose(self.folder.name, changed, CRATES)

    def check(self, path, crates=(), vitest=(), node=(), python=(), generated=(), web=False, rust_format=False, unread=False):
        got = self.pick(path)
        self.assertEqual((sorted(got.crates), sorted(got.vitest), sorted(got.node), sorted(got.python), sorted(got.generated), bool(got.web), bool(got.rust_format), got.unread, got.everything),
                         (sorted(crates), [f"tests/{t}" for t in sorted(vitest)], [f"tests/unit/{t}" for t in node], [f"tests/unit/{t}" for t in sorted(python)],
                          sorted(generated), web, rust_format, [path] if unread else [], ""), path)

    def test_a_crate_and_all_that_use_it(self):
        self.check("crates/rules/src/lib.rs", ["rules", "server", "client", "lab"], rust_format=True)
        self.check("crates/server/src/lib.rs", ["server"], rust_format=True)
        self.check("crates/client/src/water.wesl", ["client", "lab"])
        self.check("crates/server/src/page.html", ["server"])

    def test_what_only_tests_hold_or_read_stays_in_their_crate(self):
        self.check("crates/rules/tests/tables.rs", ["rules"], rust_format=True)
        self.check("crates/rules/src/data_tests.rs", ["rules"], rust_format=True)
        self.check("docs/classes/alpha.md", ["rules"])

    def test_files_read_into_or_by_a_program(self):
        self.check("assets/data/combat.toml", ["rules", "server", "client", "lab"])
        self.check("assets/models/a.glb", ["client", "lab"])
        self.check("assets/models/new/b.glb", ["client", "lab"])
        # One crate may hold another's file without using its code.
        self.check("crates/server/src/names.txt", ["server", "client", "lab"])

    def test_web_tests_by_what_they_import(self):
        self.check("web/src/b.ts", vitest=["domain/a.test.ts"], web=True)
        self.check("web/src/a.css", vitest=["domain/a.test.ts"], web=True)
        self.check("assets/icons/x-128.webp", vitest=["domain/icons.test.ts"])
        self.check("web/src/unused.ts", web=True)
        self.check("web/index.html", node=["page.test.mjs"], web=True)

    def test_source_a_web_test_reads_as_text(self):
        self.check("crates/client/src/lib.rs", ["client", "lab"], vitest=["ui/raw.test.tsx"], rust_format=True)

    def test_a_generated_file_is_checked_by_who_makes_and_who_reads_it(self):
        got = self.pick("web/src/generated/spells.js")
        self.assertEqual(list(got.crates), ["rules"])
        self.assertTrue(got.web)

    def test_scripts_by_who_imports_them(self):
        for path in ("scripts/hub/build_town_plan.py", "scripts/hub/helper.py", "assets/town.json"):
            self.check(path, python=["test_plan.py"], generated=["town plan"])
        self.check("docs/palette.json", generated=["palette"])

    def test_text_for_people_runs_nothing(self):
        self.check("docs/GAME.md", unread=True)
        self.check("planning/new.md", unread=True)

    def test_when_unsure_more_runs(self):
        got = self.pick("scripts/lonely.py")
        self.assertEqual((len(got.python), len(got.node), len(got.generated), got.crates, got.vitest), (2, 1, 3, {}, {}))
        for path in ("assets/odd.bin", "something/new.xyz", "scripts/check.sh", "scripts/checks/run.py"):
            got = self.pick(path)
            self.assertIn(path, got.everything)
            self.assertEqual((len(got.crates), len(got.vitest), len(got.python), len(got.node)), (4, 3, 2, 1), path)
            self.assertTrue(got.web and got.rust_format)
        for path in ("Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml", "crates/rules/build.rs"):
            self.assertEqual(len(self.pick(path).crates), 4, path)
        self.assertEqual(len(self.pick("package-lock.json").vitest), 3)

    def test_a_deleted_file_still_counts(self):
        self.check("crates/client/src/gone.rs", ["client", "lab"], rust_format=True)
        file = Path(self.folder.name) / "assets/data/combat.toml"
        file.unlink()
        try:
            self.assertEqual(len(self.pick("assets/data/combat.toml").crates), 4)
        finally:
            file.write_text("")

    def test_several_changes_add_up(self):
        got = self.pick("docs/GAME.md", "crates/server/src/lib.rs", "web/src/b.ts")
        self.assertEqual((sorted(got.crates), list(got.vitest), got.unread), (["server"], ["tests/domain/a.test.ts"], ["docs/GAME.md"]))


class ThisRepository(unittest.TestCase):
    """The rules hold for the real sources, as they are today."""

    @classmethod
    def setUpClass(cls):
        cls.crates = []
        for manifest in sorted(ROOT.glob("crates/*/Cargo.toml")):
            if manifest.parent.name == "arena-live-code":
                continue  # outside the workspace (ADR 0216)
            needs = set(re.findall(r'^([\w-]+) = \{ path = "\.\./', manifest.read_text(), re.M))
            cls.crates.append(affected.Crate(manifest.parent.name, f"crates/{manifest.parent.name}", needs))

    def test_every_file_compiled_into_a_crate_chooses_it(self):
        included = []
        for source in ROOT.glob("crates/*/**/*.rs"):
            for path in re.findall(r'include_(?:str|bytes)!\(\s*"([^"]+)"', source.read_text()):
                file = Path(os.path.normpath(source.parent / path))
                if file.exists():
                    included.append((source.relative_to(ROOT).parts[1], file.relative_to(ROOT).as_posix()))
        self.assertGreater(len(included), 50)
        read = affected.Reader(ROOT)
        for path in sorted({path for _, path in included}):
            chosen = affected.choose(ROOT, [path], self.crates, read).crates
            for crate in {crate for crate, of in included if of == path}:
                self.assertIn(crate, chosen, path)

    def test_every_test_is_chosen_by_a_change_of_itself(self):
        tests = [path.relative_to(ROOT).as_posix() for pattern in ("tests/unit/*.test.mjs", "tests/unit/test_*.py", "tests/domain/*.test.ts", "tests/ui/*.test.tsx")
                 for path in ROOT.glob(pattern)]
        chosen = affected.choose(ROOT, tests, self.crates)
        self.assertEqual(sorted(tests), sorted([*chosen.node, *chosen.python, *chosen.vitest]))

    def test_every_crate_is_tested_but_the_lab_and_the_browser_entry(self):
        self.assertEqual({crate.name for crate in self.crates} - set(rust_tests.CRATES), {"arena-proclab", "arena-web"})

    def test_an_example_in_a_doc_comment_is_found(self):
        with tempfile.TemporaryDirectory(prefix="arena-checks-") as folder:
            source = Path(folder) / "crates/arena-sim/src/lib.rs"
            source.parent.mkdir(parents=True)
            for text, some in (("/// ```\n/// f();\n/// ```\nfn f() {}", True), ("//! An example:\n//!\n//!     f();", True), ('#![doc = include_str!("../README.md")]', True),
                               ("/// - a list\n///     goes on", False), ("/// Plain.\nlet s = \"```\";", False)):
                source.write_text(text)
                self.assertEqual(bool(rust_tests.examples(folder)), some, text)

    def test_the_full_check_has_every_step(self):
        names = {step.name for step in main.steps(container="database", wasm=True)}
        self.assertEqual(names, {"rust format", "database", "rust test build", "rust tests", "clippy", "clippy with profiling", "clippy webgl2",
                                 "clippy webgpu", "python tests", "town plan", "shared textures", "palette", "javascript syntax", "web types", "web lint", "web format",
                                 "node tests", "web tests"})


class Running(unittest.TestCase):
    def go(self, *steps, jobs=None):
        said = []
        with tempfile.TemporaryDirectory(prefix="arena-checks-") as folder:
            return run.run([run.Step(name, ["sh", "-c", command], tuple(after)) for name, command, *after in steps], Path(folder) / "logs", jobs, said.append), "\n".join(said)

    def test_a_failed_step_is_shown_whole_and_the_rest_still_run(self):
        results, said = self.go(("bad", "echo what went wrong; exit 3"), ("needs bad", "true", "bad"), ("needs that", "true", "needs bad"), ("good", "echo unseen"))
        self.assertEqual([(r.name, r.state) for r in results], [("bad", "FAILED"), ("needs bad", "not run"), ("needs that", "not run"), ("good", "ok")])
        self.assertIn("what went wrong", said)
        self.assertIn("exit code 3", said)
        self.assertNotIn("unseen", said)

    def test_a_command_that_is_missing_fails(self):
        with tempfile.TemporaryDirectory(prefix="arena-checks-") as folder:
            self.assertEqual(run.run([run.Step("gone", ["/no/such/program"])], Path(folder) / "logs", say=lambda _: None)[0].state, "FAILED")

    def test_steps_run_side_by_side_but_in_their_order(self):
        with tempfile.TemporaryDirectory(prefix="arena-checks-") as folder:
            # Each waits for the other: only side by side do both end.
            meet = "touch {0}/{1}; for _ in $(seq 100); do [ -e {0}/{2} ] && exit 0; sleep 0.05; done; exit 1"
            results, _ = self.go(("one", meet.format(folder, "a", "b")), ("two", meet.format(folder, "b", "a")), ("last", f"[ -e {folder}/a ]", "one"))
            self.assertEqual([r.state for r in results], ["ok"] * 3)

    def test_rust_tests_run_as_they_are_built_and_a_failure_is_seen(self):
        good = "#!/bin/sh\necho 'test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured'\n"
        bad = "#!/bin/sh\necho 'test a ... FAILED'; echo 'test result: FAILED. 2 passed; 1 failed; 0 ignored'; exit 101\n"
        silent = "#!/bin/sh\n"
        for programs, end, code, said in (([good, good], 0, 0, "6 passed, 2 ignored in 2 programs"), ([good, bad], 0, 1, "test a ... FAILED"),
                                          ([silent], 0, 1, "FAILED"), ([good], 101, 1, "the build failed"), ([good], 9, 1, "the build failed"), ([], 0, 1, "0 programs")):
            with self.subTest(said), tempfile.TemporaryDirectory(prefix="arena-checks-") as folder:
                listed = Path(folder) / "list.jsonl"
                done = subprocess.Popen([sys.executable, str(ROOT / "scripts/checks/rust_tests.py"), "run", str(listed)], stdout=subprocess.PIPE, text=True)
                with listed.open("w") as out:
                    for number, text in enumerate(programs):
                        program = Path(folder) / f"p{number}"
                        program.write_text(text)
                        program.chmod(0o755)
                        out.write(json.dumps({"crate": "arena-sim", "folder": folder, "program": str(program), "source": program.name}) + "\n")
                        out.flush()
                    # A builder that is gone, as when it was killed.
                    out.write(json.dumps({"end": end} if end != 9 else {"builder": 2**22 - 1}) + "\n")
                text = done.communicate(timeout=30)[0]
                self.assertEqual(done.returncode, code, text)
                self.assertIn(said, text)

    def test_the_script_fails_when_a_step_does(self):
        code = "import sys, pathlib; sys.path.insert(0, sys.argv[1]); logs = pathlib.Path(sys.argv[2]); import main, run; main.steps = lambda *_: [run.Step('x', ['false'])]; main.database = lambda: None; main.logs = lambda: logs / 'logs'; sys.argv = ['check']; sys.exit(main.main())"
        with tempfile.TemporaryDirectory(prefix="arena-checks-") as folder:
            done = subprocess.run([sys.executable, "-c", code, str(ROOT / "scripts/checks"), folder], capture_output=True, text=True)
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn("0 of 1 steps passed", done.stdout)


if __name__ == "__main__":
    unittest.main()
