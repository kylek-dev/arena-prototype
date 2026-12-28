"""What decides which checks run on GitHub (ADR 0211): synthetic Git history
tests for the conditional full-client build and for main's proof, and tests that
nothing scripts/check.sh runs or the crates read is left out."""

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]


class History(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="arena-ci-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "scripts").mkdir()
        for name in ["client-build-needed.sh", "ci-tree-proved.sh"]:
            shutil.copyfile(ROOT / "scripts" / name, self.root / "scripts" / name)
        self.git("init", "-q")
        self.git("config", "user.name", "CI fixture")
        self.git("config", "user.email", "ci@example.invalid")
        self.base = self.commit("README.md")

    def git(self, *args):
        return subprocess.check_output(
            ["git", *args], cwd=self.root, text=True, stderr=subprocess.PIPE
        ).strip()

    def commit(self, path):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text("fixture\n")
        self.git("add", ".")
        self.git("commit", "-qm", "fixture")
        return self.git("rev-parse", "HEAD")


class BuildChangesTests(History):
    def detect(self, base, head, event="pull_request"):
        return subprocess.run(
            ["bash", "scripts/client-build-needed.sh"],
            cwd=self.root,
            env={**os.environ, "EVENT_NAME": event, "BASE_SHA": base, "HEAD_SHA": head},
            capture_output=True,
            text=True,
        )

    def test_relevant_paths(self):
        for path in [
            "Cargo.toml", "Cargo.lock", "crates/arena-client/src/main.rs",
            "crates/arena-sim/src/lib.rs", "crates/arena-headless/src/main.rs",
            "crates/new/Cargo.toml", "rust-toolchain.toml", ".cargo/config.toml",
            "assets/model.glb", "scripts/build-web.sh", ".github/workflows/ci.yml",
            "scripts/new-tool.py", "scripts/new/tool.py", "scripts/audio/pack_sounds.py",
            "scripts/vfx/make_effect_textures.py", "docs/palette.json",
            "tests/domain/fixtures/aura-contract.json",
        ]:
            with self.subTest(path=path):
                before = self.git("rev-parse", "HEAD")
                result = self.detect(before, self.commit(path))
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout.strip(), "build=true")

    def test_unrelated_paths(self):
        for path in ["docs/guide.md", "web/input.js", "tests/unit/input.test.mjs", "package.json",
                     "scripts/gear/export.py", "scripts/vfx/render_ice.py", "scripts/hub/README.md",
                     "scripts/optix-wsl.sh"]:
            self.commit(path)
        result = self.detect(self.base, self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "build=false")

    def test_dispatch_and_new_branch(self):
        for event, base in [("workflow_dispatch", ""), ("push", "0" * 40)]:
            result = self.detect(base, self.base, event)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), "build=true")

    def test_invalid_revision_fails_closed(self):
        result = self.detect("invalid-revision", self.base)
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("build=false", result.stdout)

    def test_pr_uses_merge_base_but_push_uses_previous_tip(self):
        head = self.commit("docs/guide.md")
        self.git("checkout", "-q", "--detach", self.base)
        base = self.commit("Cargo.lock")
        self.assertEqual(self.detect(base, head).stdout.strip(), "build=false")
        self.assertEqual(self.detect(base, head, "push").stdout.strip(), "build=true")

    def test_nothing_the_build_reads_is_called_offline(self):
        """Every script the build runs and every file a crate reads builds."""
        read = set()
        for script in ["build-web.sh", "build-engine.sh"]:
            code = "\n".join(
                line for line in (ROOT / "scripts" / script).read_text().splitlines()
                if not line.lstrip().startswith("#"))
            read |= set(re.findall(r"\bscripts/[\w./-]+\w", code))
        self.assertIn("scripts/prepare_character.py", read)
        for path in sorted(read):
            for name in re.findall(r"^\s*(?:import|from) (\w+)", (ROOT / path).read_text(), re.M):
                for found in (ROOT / "scripts").rglob(f"{name}.py"):
                    read.add(str(found.relative_to(ROOT)))
        # `rust` (ci.yml) tests these on every change, whatever is decided here.
        always = {"arena-sim", "arena-protocol", "arena-world", "arena-bot", "arena-headless"}
        for source in (ROOT / "crates").rglob("*.rs"):
            if source.relative_to(ROOT / "crates").parts[0] in always:
                continue
            for path in re.findall(r'"/?(?:\.\./)+((?:docs|scripts|tests|web|deploy)/[^"]+)"', source.read_text()):
                if not path.startswith("web/public/"):  # Made by the build.
                    read.add(path)
        self.assertIn("scripts/vfx/make_effect_textures.py", read)
        self.assertIn("docs/palette.json", read)
        for path in sorted(read):
            with self.subTest(path=path):
                before = self.git("rev-parse", "HEAD")
                self.assertEqual(self.detect(before, self.commit(path)).stdout.strip(), "build=true")


class ProvedTests(History):
    """Main skips only what a pull request passed on the same files."""

    def ask(self, base, head, runs="7", came="pull_request .github/workflows/ci.yml", event="push"):
        """`runs`: what GitHub lists for the tree; None: it does not answer."""
        fake = self.root / "bin"
        fake.mkdir(exist_ok=True)
        (fake / "gh").write_text(
            "#!/usr/bin/env bash\n"
            f"echo \"$2\" >> '{self.root}/asked'\n"
            + ("exit 1\n" if runs is None else
               f"case \"$2\" in *artifacts*) echo '{runs}';; *) echo '{came}';; esac\n"))
        (fake / "gh").chmod(0o755)
        result = subprocess.run(
            ["bash", "scripts/ci-tree-proved.sh"], cwd=self.root, capture_output=True, text=True,
            env={**os.environ, "PATH": f"{fake}:{os.environ['PATH']}", "EVENT_NAME": event,
                 "BASE_SHA": base, "HEAD_SHA": head, "WORKFLOW_FILE": "ci.yml",
                 "GITHUB_REPOSITORY": "example/fixture"})
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout.strip()

    def test_a_passed_tree_is_proved(self):
        head = self.commit("crates/a/src/lib.rs")
        self.assertEqual(self.ask(self.base, head), "proved=true")
        tree = self.git("rev-parse", f"{head}^{{tree}}")
        self.assertIn(f"name=proved-ci.yml-{tree}", (self.root / "asked").read_text())

    def test_anything_unclear_is_a_full_run(self):
        head = self.commit("crates/a/src/lib.rs")
        for name, kwargs in {
            "no record": {"runs": ""},
            "GitHub does not answer": {"runs": None},
            "left by another workflow": {"came": "pull_request .github/workflows/other.yml"},
            "left by a push": {"came": "push .github/workflows/ci.yml"},
            "a pull request": {"event": "pull_request"},
            "the nightly run": {"event": "schedule"},
        }.items():
            with self.subTest(name):
                self.assertEqual(self.ask(self.base, head, **kwargs), "proved=false")
        for base in ["", "0" * 40, "invalid-revision"]:
            with self.subTest(base=base):
                self.assertEqual(self.ask(base, head), "proved=false")

    def test_main_fills_the_caches_after_their_keys_change(self):
        for path in ["Cargo.toml", "Cargo.lock", "crates/a/Cargo.toml", "rust-toolchain.toml",
                     ".cargo/config.toml", ".github/workflows/ci.yml"]:
            with self.subTest(path=path):
                before = self.git("rev-parse", "HEAD")
                self.assertEqual(self.ask(before, self.commit(path)), "proved=false")


class CoverageTests(unittest.TestCase):
    """GitHub runs the steps of scripts/check.sh in several jobs at once. A
    step added there has to be added to a workflow too, and to this table."""

    # The step of `check.sh --wasm`: what runs it on GitHub, all of them.
    WHERE = {
        "rust format": ["cargo fmt --all -- --check"],
        "clippy": ["cargo clippy --workspace --all-targets --locked -- -D warnings"],
        "clippy with profiling": ["cargo clippy -p arena-world --all-targets --features profiling --locked -- -D warnings"],
        "clippy webgl2": ["cargo clippy -p arena-client -p arena-web --target wasm32-unknown-unknown --locked -- -D warnings"],
        "clippy webgpu": ["cargo clippy -p arena-client -p arena-web --target wasm32-unknown-unknown --locked --no-default-features --features webgpu -- -D warnings"],
        "rust tests": ["cargo test -p arena-sim -p arena-protocol -p arena-headless --locked",
                       "cargo test -p arena-world -p arena-bot --locked",
                       "cargo test -p arena-textures -p arena-map -p arena-palette --locked",
                       "cargo test -p arena-client --lib --locked"],
        # GitHub's machines have no uv; the tests that need it skip there.
        "python tests": ["python3 -m unittest discover -s tests/unit -p 'test_*.py'"],
        "town plan": ["python3 scripts/hub/build_town_plan.py --check"],
        "shared textures": ["python3 scripts/hub/share_textures.py --check"],
        "palette": ["node scripts/palette.mjs --check"],
        "javascript syntax": ["node --check web/input.js"],
        "web types": ["npm run typecheck"],
        "web lint": ["npm run lint"],
        "web format": ["npm run format:check"],
        "node tests": ["npm test"],
        "web tests": ["npm test"],
    }
    # They prepare a check, or run only once a doc comment has an example
    # (none has); `cargo test` on GitHub then runs all but the client's.
    PARTS = {"database", "rust test build", "rust doc tests"}
    # Steps run by a script here and by the tool itself on GitHub.
    OTHERWISE = {"rust tests", "python tests", "node tests", "web tests"}

    def setUp(self):
        sys.path.insert(0, str(ROOT / "scripts/checks"))
        self.addCleanup(sys.path.remove, str(ROOT / "scripts/checks"))
        import main
        import rust_tests
        self.steps = {step.name: step.command for step in main.steps(wasm=True, container="fixture")}
        self.crates = rust_tests.CRATES

    def test_every_local_check_runs_on_github(self):
        self.assertEqual(set(self.steps) - self.PARTS, set(self.WHERE), "scripts/checks/main.py and this table differ")
        jobs = "\n".join((ROOT / ".github/workflows" / name).read_text() for name in ["ci.yml", "client-build.yml"])
        ran = {re.sub(r"^(- )?(run: )?([A-Z_]+=\S+ )*", "", line.strip()) for line in jobs.splitlines()}
        for step, parts in self.WHERE.items():
            for part in parts:
                self.assertIn(part, ran, f"no workflow runs {step}")

    def test_the_commands_are_the_same(self):
        for step in set(self.WHERE) - self.OTHERWISE:
            command = " ".join(self.steps[step]).replace(sys.executable, "python3").replace("--silent ", "")
            with self.subTest(step=step):
                self.assertEqual([command], self.WHERE[step])

    def test_the_same_crates_and_web_tests(self):
        tested = re.findall(r"-p (\S+)", " ".join(self.WHERE["rust tests"]))
        self.assertEqual(sorted(tested), sorted(self.crates))
        scripts = json.loads((ROOT / "package.json").read_text())["scripts"]
        ours = [self.steps[step][-1] for step in ("node tests", "web tests")]
        self.assertEqual(scripts["test"], " && ".join(f"npm run {name}" for name in ours))


if __name__ == "__main__":
    unittest.main()
