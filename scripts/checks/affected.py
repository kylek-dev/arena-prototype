"""Which checks a set of changed files can affect (scripts/check-changed.sh).

Nothing here is a list someone must keep up to date: crates come from Cargo's
own dependency graph, and what a crate, a script or a test reads comes from
the paths written in its source (imports, `include_str!`, `"../../assets"`,
`import.meta.glob`). A path cut short by a placeholder counts as its whole
folder. A file that no rule knows runs everything.
"""

import fnmatch
import os
import re
from dataclasses import dataclass, field
from pathlib import Path

# One quoted text on one line. Backquotes count: JavaScript templates.
LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"|\'((?:[^\'\\\n]|\\.)*)\'|`([^`\n]*)`')
RUST_LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"')
PYTHON_IMPORT = re.compile(r"^\s*(?:from\s+([\w.]+)\s+import\s+(.+)|import\s+(.+))$", re.M)
SOURCES = (".py", ".mjs", ".js", ".ts", ".tsx", ".css", ".sh")
SUFFIXES = ("", ".ts", ".tsx", ".js", ".mjs", ".d.ts", ".py", "/index.ts", "/index.tsx")

# Text for people: read by no check unless a source names it.
PROSE = ("*.md", "docs/*", "planning/*", "LICENSE", ".vscode/*", ".claude/*", ".github/*", ".gitignore", ".gitattributes", "*.patch")
# What decides how every crate, or every web test, is built or run.
RUST_ROOTS = ("Cargo.toml", "Cargo.lock", "rust-toolchain*", ".cargo/*", ".config/*", "rustfmt.toml", "clippy.toml", "*/build.rs")
WEB_ROOTS = ("package.json", "package-lock.json", "tsconfig.json", "biome.json", "vite.config.ts", "vitest.config.ts", "tests/ui/setup.ts")
ALWAYS_ALL = ("scripts/check.sh", "scripts/check-changed.sh", "scripts/checks/*")


def matches(path, patterns):
    return any(fnmatch.fnmatchcase(path, pattern) for pattern in patterns)


def only_tests(path):
    """Whether a crate's source file is compiled into its own tests alone:
    `tests.rs`, `data_tests.rs` or anything in a folder `tests`."""
    return path.startswith("crates/") and ("/tests/" in path or path.endswith(("/tests.rs", "_tests.rs")))


def under(path, places):
    """Whether `path` is one of `places` or lies in one that is a folder."""
    return "" in places or path in places or any(str(parent) in places for parent in Path(path).parents if str(parent) != ".")


class Reader:
    """The repository paths that sources name."""

    def __init__(self, root, changed=()):
        self.root = Path(root)
        # A deleted file is still named by those who read it.
        self.gone = {path for path in changed if not (self.root / path).exists()}
        self.gone |= {str(parent) for path in set(self.gone) for parent in Path(path).parents if not (self.root / parent).exists()}
        self.tops = {entry.name for entry in self.root.iterdir() if entry.is_dir() and entry.name not in (".git", "node_modules", "target", "dist")}
        self.tops |= {path.split("/")[0] for path in self.gone if "/" in path}
        self.scripts = {}
        for path in sorted((self.root / "scripts").rglob("*.py")) if (self.root / "scripts").is_dir() else []:
            self.scripts.setdefault(path.stem, set()).add(path.relative_to(self.root).as_posix())
        for path in self.gone:
            if path.startswith("scripts/") and path.endswith(".py"):
                self.scripts.setdefault(Path(path).stem, set()).add(path)
        self.known, self.closed = {}, {}

    def there(self, path):
        return path in self.gone or (self.root / path).exists()

    def resolve(self, text, folders, words):
        """The paths `text` names, seen from the repository and `folders`.
        `words`: whether a folder's bare name counts ("assets")."""
        text = text.split("?")[0].strip()
        whole = re.split(r"[*{$%]", text)[0]
        cut = whole != text
        if cut:
            whole = whole[: whole.rfind("/") + 1]
        if not whole or len(whole) > 300 or any(c in whole for c in "\\\n<>|;") or "://" in whole:
            return set()
        found = set()
        climbs = whole.startswith((".", "/.."))
        for folder in folders if climbs or "/" in whole or "." in whole else ():
            path = os.path.normpath(os.path.join(folder, whole.lstrip("/")))
            path = "" if path == "." else path
            if path.startswith(".."):
                continue
            for suffix in ("",) if cut else SUFFIXES:
                if path + suffix and self.there(path + suffix) and (suffix == "" or not (self.root / (path + suffix)).is_dir()):
                    found.add(path + suffix)
        plain = os.path.normpath(re.sub(r"^(?:\.{0,2}/)+", "", whole) or ".")
        if plain.split("/")[0] in self.tops and (words or "/" in whole) and self.there(plain):
            found.add(plain)
        return {path for path in found if path not in ("", ".")}

    def named(self, source, folders=(), rust=False):
        """What one source file names."""
        key = (source, rust)
        if key not in self.known:
            try:
                text = (self.root / source).read_text(errors="replace")
            except OSError:
                text = ""
            if source.endswith(".py"):
                # ROOT / "scripts" / "hub" is one path.
                text = re.sub(r"""["']\s*/\s*["']""", "/", text)
            here = os.path.dirname(source)
            found, words = set(), rust or source.endswith((".py", ".mjs"))
            for match in (RUST_LITERAL if rust else LITERAL).finditer(text):
                literal = next(group for group in match.groups() if group is not None)
                found |= self.resolve(literal, (here, *folders), words)
            if source.endswith(".py"):
                for match in PYTHON_IMPORT.finditer(text):
                    for name in re.findall(r"\w+", " ".join(filter(None, match.groups()))):
                        found |= self.scripts.get(name, set())
            self.known[key] = found - {source}
        return self.known[key]

    def closure(self, source):
        """What a script or test reads, itself and through what it imports."""
        if source not in self.closed:
            seen, queue = {source}, [source]
            while queue:
                reader = queue.pop()
                for path in self.named(reader):
                    # A page's module may name a Python script in a comment;
                    # it cannot run one.
                    page = reader.endswith((".ts", ".tsx", ".css")) and path.endswith((".py", ".sh"))
                    if path not in seen and not page:
                        seen.add(path)
                        if path.endswith(SOURCES) and (self.root / path).is_file():
                            queue.append(path)
            self.closed[source] = seen
        return self.closed[source]


@dataclass
class Crate:
    name: str
    folder: str
    needs: set = field(default_factory=set)


def crates_of(metadata, root):
    """The workspace's crates from `cargo metadata --no-deps`."""
    names = {package["name"] for package in metadata["packages"]}
    return [Crate(package["name"], os.path.relpath(os.path.dirname(package["manifest_path"]), root).replace(os.sep, "/"),
                  {need["name"] for need in package["dependencies"] if need["name"] in names} - {package["name"]})
            for package in metadata["packages"]]


@dataclass
class Choice:
    """What to run, and for each part the first reason it was chosen."""
    crates: dict = field(default_factory=dict)
    rust_format: str = ""
    vitest: dict = field(default_factory=dict)
    node: dict = field(default_factory=dict)
    python: dict = field(default_factory=dict)
    generated: dict = field(default_factory=dict)
    web: str = ""
    unread: list = field(default_factory=list)
    everything: str = ""


GENERATED = {
    "town plan": "scripts/hub/build_town_plan.py",
    "shared textures": "scripts/hub/share_textures.py",
    "palette": "scripts/palette.mjs",
}


def choose(root, changed, crates, read=None):
    """The checks that a change of the files `changed` can affect. `read`: a
    Reader to use again, if none of the files is gone."""
    root = Path(root)
    changed = sorted(set(changed))
    read = read or Reader(root, changed)
    out = Choice()

    def listed(pattern):
        return sorted(path.relative_to(root).as_posix() for path in root.glob(pattern))

    vitest = listed("tests/domain/**/*.test.ts") + listed("tests/ui/**/*.test.tsx")
    node, python = listed("tests/unit/*.test.mjs"), listed("tests/unit/test_*.py")

    # What each crate's code reads, and what only its tests read: a change of
    # the latter cannot reach the crates that use it.
    reads, tests_read = {}, {}
    for crate in crates:
        reads[crate.name], tests_read[crate.name] = {crate.folder}, set()
        for source in (root / crate.folder).rglob("*.rs"):
            source = source.relative_to(root).as_posix()
            into = tests_read if only_tests(source) else reads
            # Not all crates at once: that is Cargo's graph to say.
            into[crate.name] |= read.named(source, (crate.folder,), rust=True) - {"crates"}

    def touch(crate, why):
        todo = [(crate, why)]
        reached = set()
        while todo:
            name, reason = todo.pop(0)
            if name not in reached:
                reached.add(name)
                out.crates.setdefault(name, reason)
                todo += [(other.name, f"depends on {name}") for other in crates if name in other.needs]

    def all_rust(why):
        for crate in crates:
            out.crates.setdefault(crate.name, why)
        out.rust_format = out.rust_format or why

    def all_web(why):
        out.web = out.web or why
        for test in vitest:
            out.vitest.setdefault(test, why)

    def all_scripts(why):
        for test in node:
            out.node.setdefault(test, why)
        for test in python:
            out.python.setdefault(test, why)
        for name in GENERATED:
            out.generated.setdefault(name, why)

    def everything(why):
        out.everything = out.everything or why
        all_rust(why), all_web(why), all_scripts(why)

    for path in changed:
        hit = False
        if matches(path, ALWAYS_ALL):
            everything(f"{path} decides how checks run")
            continue
        if matches(path, RUST_ROOTS):
            all_rust(path)
            hit = True
        if matches(path, WEB_ROOTS):
            all_web(path)
            hit = True
        if path.endswith(".rs"):
            out.rust_format = out.rust_format or path
        for crate in crates:
            if under(path, reads[crate.name]) and not only_tests(path):
                touch(crate.name, path)
                hit = True
            elif under(path, reads[crate.name] | tests_read[crate.name]):
                out.crates.setdefault(crate.name, path)
                hit = True
        for tests, chosen in ((vitest, out.vitest), (node, out.node), (python, out.python)):
            for test in tests:
                if under(path, read.closure(test)):
                    chosen.setdefault(test, path)
                    hit = True
        for name, script in GENERATED.items():
            if under(path, read.closure(script)):
                out.generated.setdefault(name, path)
                hit = True
        # Types, lint and format look at these as a whole.
        if path.startswith(("web/", "tests/ui/", "tests/domain/")) or matches(path, ("*.ts", "*.json")) and "/" not in path:
            out.web = out.web or path
            if not hit and not path.endswith((".ts", ".tsx", ".html", ".css")):
                all_web(f"{path}: no test names it")
            hit = True
        if hit:
            continue
        if matches(path, PROSE):
            out.unread.append(path)
        elif path.startswith(("scripts/", ".agents/", "tests/unit/", "deploy/")):
            all_scripts(f"{path}: no test names it")
        elif path.startswith("tests/browser/"):
            out.unread.append(path)
        else:
            everything(f"{path}: no rule knows it")
    return out
