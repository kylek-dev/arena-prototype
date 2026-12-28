"""Parsers that turn the repository's structured files into the game graph.

Standard library only. Each parser reads one kind of source and adds nodes and
edges; references to things defined elsewhere become placeholders until (or
unless) their definition is read, so a dangling id stays visible as a
placeholder node instead of vanishing.

Only structure is parsed: TOML and JSON data, ADR headers and links, the
provenance file's sections, backticked paths and Meshy task ids, and checkbox
items in planning docs. Prose is never interpreted beyond those patterns.
"""
from __future__ import annotations

import json
import os
import re
import tomllib
from pathlib import Path

from .model import Graph

# ---------------------------------------------------------------- helpers


def rel(root: Path, path: Path) -> str:
    return path.relative_to(root).as_posix()


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")[:80]


def array_lines(text: str, name: str) -> list[int]:
    """1-based line of each `[[name]]` header, in file order (as tomllib lists them)."""
    want = f"[[{name}]]"
    return [i + 1 for i, line in enumerate(text.splitlines()) if line.strip() == want]


def table_lines(text: str, prefix: str) -> dict[str, int]:
    """`[prefix.<key>]` header lines by key (quoted or bare keys)."""
    pat = re.compile(r"^\[\s*" + re.escape(prefix) + r"\.(\"([^\"]+)\"|([A-Za-z0-9_-]+))\s*\]\s*(#.*)?$")
    out: dict[str, int] = {}
    for i, line in enumerate(text.splitlines()):
        m = pat.match(line.strip())
        if m:
            out.setdefault(m.group(2) or m.group(3), i + 1)
    return out


def line_of(text: str, needle: str, start: int = 0) -> int | None:
    """1-based line of the first occurrence of `needle` at or after character `start`."""
    i = text.find(needle, start)
    return None if i < 0 else text.count("\n", 0, i) + 1


def nth(seq: list, i: int):
    return seq[i] if i < len(seq) else None


def expand_braces(token: str) -> list[str]:
    """`a/{b,c}-{1,2}.x` -> the four paths (no nesting inside one group)."""
    m = re.search(r"\{([^{}]*)\}", token)
    if not m:
        return [token]
    out = []
    for part in m.group(1).split(","):
        out.extend(expand_braces(token[: m.start()] + part.strip() + token[m.end():]))
    return out


def walk(value, path=()):
    """Yield (key_path, key, value) for every dict entry in a nested value."""
    if isinstance(value, dict):
        for k, v in value.items():
            yield path, k, v
            yield from walk(v, path + (k,))
    elif isinstance(value, list):
        for i, v in enumerate(value):
            yield from walk(v, path + (i,))


def walk_dicts(value, path=()):
    """Yield (key_path, dict) for every dict in a nested value, the outermost first."""
    if isinstance(value, dict):
        yield path, value
        for k, v in value.items():
            yield from walk_dicts(v, path + (k,))
    elif isinstance(value, list):
        for i, v in enumerate(value):
            yield from walk_dicts(v, path + (i,))


def effect_types(effects) -> list[str]:
    seen: list[str] = []
    for _, k, v in walk(effects):
        if k == "type" and isinstance(v, str) and v not in seen:
            seen.append(v)
    return seen


def file_kind(path: str) -> str:
    if path.endswith("/"):
        return "dir"
    ext = os.path.splitext(path)[1].lower()
    return {
        ".toml": "data", ".json": "data", ".md": "doc", ".rs": "code", ".py": "script",
        ".sh": "script", ".mjs": "code", ".ts": "code", ".tsx": "code", ".js": "code",
        ".glb": "model", ".gltf": "model", ".webp": "image", ".png": "image", ".jpg": "image",
        ".jpeg": "image", ".wgsl": "shader", ".wesl": "shader", ".css": "style", ".html": "page",
    }.get(ext, "file")


# The spells' looks: a folder of files read as one.
VISUALS = "assets/data/visuals/"


class Ctx:
    """Shared state while building: the graph, the root and the lookup tables."""

    def __init__(self, root: Path):
        self.root = root
        self.g = Graph()
        self.crates = sorted(p.name for p in (root / "crates").glob("*") if (p / "Cargo.toml").exists())
        self.ability_index: dict[str, list[str]] = {}  # ability id -> node ids
        self.unit_index: dict[str, list[str]] = {}
        self.melee_mm: int | None = None
        self._data_names: dict[str, list[str]] | None = None

    def data_by_name(self) -> dict[str, list[str]]:
        """Data files by base name, for bare names like `combat.toml` in prose."""
        if self._data_names is None:
            self._data_names = {}
            for p in data_files(self.root):
                if p.startswith(VISUALS):
                    continue  # named as their classes' files are
                self._data_names.setdefault(os.path.basename(p), []).append(p)
        return self._data_names

    def file(self, path: str) -> str:
        """The File node of a repository path (created on first use)."""
        path = path.rstrip("/") + ("/" if (self.root / path).is_dir() else "")
        nid = "file:" + path
        if nid not in self.g.nodes:
            self.g.add("File", nid, path, path, None, path=path, kind=file_kind(path),
                       on_disk=(self.root / path).exists())
            m = re.match(r"crates/([^/]+)/", path)
            if m and m.group(1) in self.crates:
                self.g.link("PART_OF", nid, self.component(m.group(1)))
        return nid

    def component(self, crate: str) -> str:
        nid = "component:" + crate
        if nid not in self.g.nodes:
            src = f"crates/{crate}/Cargo.toml"
            desc = None
            cargo = self.root / src
            if cargo.exists():
                m = re.search(r'^description\s*=\s*"([^"]*)"', read(cargo), re.M)
                desc = m.group(1) if m else None
            self.g.add("Component", nid, crate, src, 1, kind="crate", path=f"crates/{crate}/", description=desc)
        return nid

    def resolve_path(self, token: str, base: str | None = None) -> list[str]:
        """Repository paths an in-text reference names (existing files or dirs only)."""
        token = token.strip().rstrip(".,;:")
        if not token.startswith("../"):
            token = token.lstrip(".,;:")
        token = re.sub(r"#.*$", "", token)
        token = re.sub(r":\d+(-\d+)?$", "", token)
        if not token or " " in token or "*" in token or token.startswith(("http:", "https:", "mailto:")):
            return []
        out = []
        for t in expand_braces(token):
            cands = []
            if base is not None and not t.startswith("/"):
                cands.append(os.path.normpath(os.path.join(base, t)))
            cands += [t.lstrip("/"), "assets/" + t.lstrip("/")]
            for c in cands:
                c = c.replace("\\", "/")
                if c.startswith("..") or c in (".", ""):
                    continue
                if (self.root / c).exists():
                    out.append(c + ("/" if (self.root / c).is_dir() and not c.endswith("/") else ""))
                    break
        return out


# ---------------------------------------------------------------- combat data


def parse_combat(ctx: Ctx) -> None:
    path = ctx.root / "assets/data/combat.toml"
    if not path.exists():
        return
    text, src = read(path), rel(ctx.root, path)
    d = tomllib.loads(text)
    g = ctx.g
    ctx.melee_mm = d.get("melee_reach_mm")
    school_lines = array_lines(text, "schools")
    for i, s in enumerate(d.get("schools", [])):
        g.add("School", "school:" + s["id"].lower(), s["id"], src, nth(school_lines, i),
              physical=s.get("physical", False), silence_exempt=s.get("silence_exempt", False))
    shared_lines = array_lines(text, "shared_abilities")
    for i, a in enumerate(d.get("shared_abilities", [])):
        add_ability(ctx, "shared", a, src, nth(shared_lines, i), shared=True)


def add_ability(ctx: Ctx, cid: str, a: dict, src: str, line: int | None, shared: bool = False) -> str:
    g = ctx.g
    nid = f"ability:{cid}/{a['id']}"
    effects = a.get("effects", [])
    rng = a.get("range_mm")
    melee = rng == "melee"
    damage = sum(e.get("amount", 0) for e in effects if e.get("type") == "Damage" and isinstance(e.get("amount"), int))
    heal = sum(e.get("amount", 0) for e in effects if e.get("type") == "Heal" and isinstance(e.get("amount"), int))
    g.add(
        "Ability", nid, a.get("name", a["id"]), src, line,
        ability_id=a["id"], class_id=cid, shared=shared, passive=bool(a.get("passive", False)),
        school=a.get("school"), target_type=a.get("target_type"), resource=a.get("resource"),
        resource_cost=a.get("resource_cost"), health_cost=a.get("health_cost") if isinstance(a.get("health_cost"), int) else None,
        cast_time_ms=a.get("cast_time_ms"), cooldown_ms=a.get("cooldown_ms"), gcd=a.get("gcd"),
        range_mm=(ctx.melee_mm if melee else rng) if isinstance(rng, int) or melee else None, melee=melee,
        dispel=a.get("dispel"), weapon=bool(a.get("weapon", False)), channel=bool(a.get("channel")),
        area=("area" in a), cast_while_moving=a.get("cast_while_moving"),
        damage=damage or None, heal=heal or None, effect_types=effect_types(effects),
        icon_id=a.get("icon_id"), vfx_id=a.get("vfx_id"), tooltip=a.get("tooltip"),
        charges=a.get("charges"),
    )
    ctx.ability_index.setdefault(a["id"], []).append(nid)
    if a.get("icon_id"):
        g.link("HAS_ICON", nid, icon_ref(ctx, a["icon_id"], src, line))
    if a.get("vfx_id"):
        g.link("HAS_LOOK", nid, look_ref(ctx, a["vfx_id"], src, line))
    if a.get("school"):
        sid = "school:" + a["school"].lower()
        g.ensure("School", sid, a["school"], src, line)
        g.link("IN_SCHOOL", nid, sid)
    return nid


def icon_ref(ctx: Ctx, icon: str, src: str, line: int | None) -> str:
    nid = "icon:" + icon
    ctx.g.ensure("Icon", nid, icon, src, line, icon_id=icon, painted=False, in_manifest=False)
    return nid


def look_ref(ctx: Ctx, look: str, src: str, line: int | None) -> str:
    nid = "look:" + look
    ctx.g.ensure("VfxLook", nid, look, src, line, look_id=look)
    return nid


def parse_classes(ctx: Ctx) -> None:
    g = ctx.g
    later: list[tuple[str, str, dict, str, int | None]] = []  # deferred references
    for path in sorted((ctx.root / "assets/data/classes").glob("*.toml")):
        text, src = read(path), rel(ctx.root, path)
        d = tomllib.loads(text)
        cid = d["id"]
        cnode = "class:" + cid
        aa = d.get("auto_attack") or {}
        attack = d.get("attack") or {}
        g.add(
            "Class", cnode, d.get("name", cid), src, line_of(text, "\nid = ") and line_of(text, "\nid = ") + 1,
            class_id=cid, role=d.get("role"), colour=d.get("colour"), health_pool=d.get("health_pool"),
            fixture=bool(d.get("fixture", False)), custom_only=bool(d.get("custom_only", False)),
            playable=d.get("playable"), includes=d.get("includes"), summary=d.get("summary"),
            guide_checked=bool((d.get("guide") or {}).get("checked", False)), emblem=d.get("emblem"),
            attack_weapon=bool(attack.get("weapon", False)), attack_icon=attack.get("icon_id"),
            attack_spell=attack.get("spell"), auto_attack_weapon=aa.get("weapon"),
            swing_ms=aa.get("swing_ms"), swing_damage=aa.get("damage"),
        )
        if d.get("colour"):
            g.link("COLOURED", cnode, swatch_ref(ctx, d["colour"], src, line_of(text, "colour =")))
        if d.get("emblem"):
            g.link("HAS_EMBLEM", cnode, icon_ref(ctx, d["emblem"], src, line_of(text, "emblem =")))
        if attack.get("icon_id"):
            g.link("ATTACK_ICON", cnode, icon_ref(ctx, attack["icon_id"], src, line_of(text, "attack =")))
        res_lines = array_lines(text, "resources")
        for i, r in enumerate(d.get("resources", [])):
            rid = f"resource:{cid}/{r['id'].lower()}"
            g.add("Resource", rid, r["id"], src, nth(res_lines, i), class_id=cid, max=r.get("max"),
                  start=r.get("start"), decays="decay" in r, gains=len(r.get("gains", [])))
            g.link("HAS_RESOURCE", cnode, rid)
        for kind in ("units", "anchors"):
            ulines = array_lines(text, kind)
            for i, u in enumerate(d.get(kind, [])):
                uid = f"unit:{cid}/{u['id']}"
                g.add("Unit", uid, u.get("name", u["id"]), src, nth(ulines, i), unit_id=u["id"], class_id=cid,
                      kind=kind[:-1], model=u.get("model"), school=u.get("school"),
                      health_percent=u.get("health_percent"), lifetime_ms=u.get("lifetime_ms"), cap=u.get("cap"))
                ctx.unit_index.setdefault(u["id"], []).append(uid)
                g.link("HAS_UNIT", cnode, uid)
                if u.get("school"):
                    g.ensure("School", "school:" + u["school"].lower(), u["school"], src, nth(ulines, i))
                    g.link("IN_SCHOOL", uid, "school:" + u["school"].lower())
                later.append((cid, uid, u, src, nth(ulines, i)))
        ab_lines = array_lines(text, "abilities")
        for i, a in enumerate(d.get("abilities", [])):
            aid = add_ability(ctx, cid, a, src, nth(ab_lines, i))
            g.link("HAS_ABILITY", cnode, aid)
            if a.get("resource") and a["resource"] != "None":
                rid = f"resource:{cid}/{a['resource'].lower()}"
                g.ensure("Resource", rid, a["resource"], src, nth(ab_lines, i), class_id=cid)
                g.link("SPENDS", aid, rid, amount=a.get("resource_cost"))
            later.append((cid, aid, a, src, nth(ab_lines, i)))
        pas_lines = array_lines(text, "passives")
        for i, p in enumerate(d.get("passives", [])):
            pid = f"passive:{cid}/{p['id']}"
            g.add("Passive", pid, p.get("name", p["id"]), src, nth(pas_lines, i), passive_id=p["id"], class_id=cid,
                  icon_id=p.get("icon_id"), effect_types=effect_types(p.get("effects", [])), kit_rule=p.get("kit_rule"))
            g.link("HAS_PASSIVE", cnode, pid)
            if p.get("icon_id"):
                g.link("HAS_ICON", pid, icon_ref(ctx, p["icon_id"], src, nth(pas_lines, i)))
            later.append((cid, pid, p, src, nth(pas_lines, i)))
        if attack.get("spell"):
            later.append((cid, cnode, {"attack": {"ability": attack["spell"]}}, src, line_of(text, "attack =")))
    # Shared abilities are appended to every kit (arena_sim::data, ADR 0104).
    for nid in [n for n in g.nodes if n.startswith("ability:shared/")]:
        for c in g.by_label("Class"):
            g.link("HAS_ABILITY", c.id, nid, shared=True)
    # References between abilities, passives and units, now that all are known.
    for cid, nid, data, src, line in later:
        for path, d in walk_dicts(data):
            via = d.get("type") if isinstance(d.get("type"), str) else next(
                (str(p) for p in reversed(path) if isinstance(p, str)), "self")
            refs = []
            if isinstance(d.get("ability"), str):
                refs.append(d["ability"])
            if isinstance(d.get("abilities"), list):
                refs += [x for x in d["abilities"] if isinstance(x, str)]
            for ref in refs:
                target = resolve_ability(ctx, cid, ref)
                if target:
                    etype = "ATTACK_SPELL" if nid.startswith("class:") else ("GRANTS" if nid.startswith("passive:") else "REFERS_TO")
                    g.link(etype, nid, target, via=via, line=line)
            for key in ("unit", "anchor"):
                if isinstance(d.get(key), str):
                    target = resolve_unit(ctx, cid, d[key])
                    if target:
                        etype = {"Summon": "SUMMONS", "OpenAnchor": "OPENS"}.get(d.get("type"), "USES_UNIT")
                        g.link(etype, nid, target, via=via)


def resolve_ability(ctx: Ctx, cid: str, ref: str) -> str | None:
    own = f"ability:{cid}/{ref}"
    if own in ctx.g.nodes:
        return own
    shared = f"ability:shared/{ref}"
    if shared in ctx.g.nodes:
        return shared
    hits = ctx.ability_index.get(ref, [])
    return hits[0] if len(hits) == 1 else None


def resolve_unit(ctx: Ctx, cid: str, ref: str) -> str | None:
    own = f"unit:{cid}/{ref}"
    if own in ctx.g.nodes:
        return own
    hits = ctx.unit_index.get(ref, [])
    return hits[0] if len(hits) == 1 else None


def parse_bots(ctx: Ctx) -> None:
    g = ctx.g
    for path in sorted((ctx.root / "assets/data/bots").glob("*.toml")):
        text, src = read(path), rel(ctx.root, path)
        d = tomllib.loads(text)
        cid = d.get("class", path.stem)
        bid = "bot:" + path.stem
        rules = d.get("rules", [])
        g.add("Bot", bid, f"{path.stem} bot", src, 1, class_id=cid, rules=len(rules))
        g.ensure("Class", "class:" + cid, cid, src, 1)
        g.link("PLAYS", bid, "class:" + cid)
        rlines = array_lines(text, "rules")
        for i, r in enumerate(rules):
            if isinstance(r.get("ability"), str):
                t = resolve_ability(ctx, cid, r["ability"])
                if t:
                    g.link("CASTS", bid, t, rule=i + 1, line=nth(rlines, i))
            for _, key, val in walk(r.get("when", [])):
                if key == "ability" and isinstance(val, str):
                    t = resolve_ability(ctx, cid, val)
                    if t:
                        g.link("WATCHES", bid, t, rule=i + 1, line=nth(rlines, i))


# ---------------------------------------------------------------- icons, palette, visuals


def swatch_ref(ctx: Ctx, swatch: str, src: str, line: int | None) -> str:
    nid = "swatch:" + swatch
    ctx.g.ensure("Swatch", nid, swatch, src, line, swatch_id=swatch)
    return nid


def parse_palette(ctx: Ctx) -> set[str]:
    path = ctx.root / "docs/palette.json"
    if not path.exists():
        return set()
    text, src = read(path), rel(ctx.root, path)
    d = json.loads(text)
    ids = set()
    for fam in d.get("families", []):
        for s in fam.get("swatches", []):
            ctx.g.add("Swatch", "swatch:" + s["id"], s["id"], src, line_of(text, f'"id": "{s["id"]}"'),
                      swatch_id=s["id"], hex=s.get("hex"), family=fam.get("name"), use=s.get("use"))
            ids.add(s["id"])
    return ids


def parse_icons(ctx: Ctx) -> None:
    g = ctx.g
    spells = ctx.root / "assets/icons/spells"
    files: dict[str, set[str]] = {}
    if spells.is_dir():
        for f in spells.iterdir():
            m = re.match(r"(.+)-(128|256)\.webp$", f.name)
            if m:
                files.setdefault(m.group(1), set()).add(m.group(2))
    man = ctx.root / "assets/icons/manifest.json"
    listed = set()
    if man.exists():
        text, src = read(man), rel(ctx.root, man)
        for e in json.loads(text).get("icons", []):
            icon = e["icon"]
            listed.add(icon)
            g.add("Icon", "icon:" + icon, icon, src, line_of(text, f'"icon": "{icon}"'), icon_id=icon,
                  class_id=e.get("class"), kind=e.get("kind"), for_id=e.get("id"), for_name=e.get("name"),
                  in_manifest=True, painted=files.get(icon) == {"128", "256"},
                  sizes=sorted(files.get(icon, ())))
    for icon, sizes in sorted(files.items()):
        if icon in listed:
            continue
        node = g.add("Icon", "icon:" + icon, icon, f"assets/icons/spells/{icon}-{max(sizes)}.webp", None,
                     icon_id=icon, in_manifest=False, painted=sizes == {"128", "256"}, sizes=sorted(sizes))
        node.props["painted"] = sizes == {"128", "256"}
    # Icons referenced by data before the manifest was read: settle their paint state.
    for n in g.by_label("Icon"):
        n.props["painted"] = files.get(n.props.get("icon_id", n.name)) == {"128", "256"}


def parse_visuals(ctx: Ctx, swatches: set[str]) -> None:
    """The looks: many files that count as one (ADR 0213)."""
    parts = []
    for name in data_files(ctx.root):
        if name.startswith(VISUALS):
            text = read(ctx.root / name)
            parts.append((name, text, tomllib.loads(text)))
    emitters = {eid for _, _, d in parts for eid in d.get("emitters", {}) or {}}
    for src, text, d in parts:
        parse_looks(ctx, swatches, emitters, src, text, d)
    for src, text, d in parts:  # once every look is known
        parse_look_users(ctx, src, text, d)


def parse_looks(ctx: Ctx, swatches: set[str], all_emitters: set[str], src: str, text: str, d: dict) -> None:
    g = ctx.g
    emitters = d.get("emitters", {}) or {}
    e_lines = table_lines(text, "emitters")
    for eid, e in emitters.items():
        g.add("Emitter", "emitter:" + eid, eid, src, e_lines.get(eid), emitter_id=eid, kind=e.get("kind"),
              sprite=e.get("sprite"), at=e.get("at"))
    known_parts = {"cast", "projectile", "beam", "impact", "aura", "ground", "trail", "swing"}
    for table, gen in (("vfx", 1), ("fx", 2)):
        lines = table_lines(text, table)
        for lid, look in (d.get(table, {}) or {}).items():
            nid = "look:" + lid
            parts = [k for k, v in look.items() if isinstance(v, dict) and k not in ("tint",)]
            g.add("VfxLook", nid, lid, src, lines.get(lid), look_id=lid, generation=gen,
                  parts=parts, clip=look.get("clip"), role=look.get("role"),
                  standard_parts=[p for p in parts if p in known_parts])
            for kpath, key, val in walk(look):
                where = ".".join(str(p) for p in kpath + (key,))
                vals = val if isinstance(val, list) else [val]
                for v in vals:
                    if not isinstance(v, str):
                        continue
                    if v in swatches:
                        g.link("TINTED", nid, "swatch:" + v, role=where)
                    elif v in all_emitters:
                        g.link("USES_EMITTER", nid, "emitter:" + v, part=str(kpath[0]) if kpath else key)


def parse_look_users(ctx: Ctx, src: str, text: str, d: dict) -> None:
    g = ctx.g
    for school, s in (d.get("schools", {}) or {}).items():
        sid = "school:" + school.lower()
        g.ensure("School", sid, school, src, line_of(text, f"\n{school} = "))
        g.nodes[sid].props.update({k: s.get(k) for k in ("core", "glow", "fallback") if s.get(k)})
        for role in ("core", "glow"):
            if s.get(role):
                g.link("TINTED", sid, swatch_ref(ctx, s[role], src, None), role=role)
        if s.get("fallback"):
            g.link("FALLBACK_LOOK", sid, look_ref(ctx, s["fallback"], src, None))
    c_lines = table_lines(text, "classes")
    for cid, c in (d.get("classes", {}) or {}).items():
        cnode = "class:" + cid
        g.ensure("Class", cnode, cid, src, c_lines.get(cid))
        if c.get("swing"):
            g.link("SWING_LOOK", cnode, look_ref(ctx, c["swing"], src, c_lines.get(cid)), line=c_lines.get(cid))
        if c.get("weapon"):
            apath = "assets/" + c["weapon"]
            stem = os.path.splitext(os.path.basename(c["weapon"]))[0]
            alt = f"assets/{os.path.dirname(c['weapon'])}/{stem}/{stem}.glb"
            if not (ctx.root / apath).exists() and (ctx.root / alt).exists():
                apath = alt  # the served path is flattened at build time
            aid = "asset:" + c["weapon"]
            g.add("Asset", aid, os.path.basename(c["weapon"]), src, c_lines.get(cid), path=apath,
                  kind="weapon", on_disk=(ctx.root / apath).exists())
            g.link("HOLDS", cnode, aid)
    u_lines = table_lines(text, "units")
    for table in ("units", "anchors"):
        for uid, u in (d.get(table, {}) or {}).items():
            target = resolve_unit(ctx, "", uid)
            if not target:
                continue
            for role, look in u.items():
                if isinstance(look, str):
                    g.link("UNIT_LOOK", target, look_ref(ctx, look, src, u_lines.get(uid)), role=role)
    for ability, look in (d.get("procs", {}) or {}).items():
        t = resolve_ability(ctx, "", ability)
        if t and isinstance(look, str):
            g.link("PROC_LOOK", t, look_ref(ctx, look, src, line_of(text, f"\n{ability} = ")))


# ---------------------------------------------------------------- character kits and hub models


def parse_kits(ctx: Ctx) -> None:
    g = ctx.g
    for path in sorted((ctx.root / "assets/characters/kits").glob("*/kit.json")):
        text, src = read(path), rel(ctx.root, path)
        d = json.loads(text)
        kid = d.get("id", path.parent.name)
        knode = "kit:" + kid
        g.add("Kit", knode, kid, src, 1, kit_id=kid, ancestry=d.get("ancestry"), body=d.get("body"),
              license=d.get("license"), height=d.get("top"), eyes=d.get("eyes"), model=d.get("path"),
              materials=sorted((d.get("materials") or {}).keys()))
        if d.get("ancestry"):
            g.add("Ancestry", "ancestry:" + d["ancestry"], d["ancestry"], src, line_of(text, '"ancestry"'))
            g.link("OF_ANCESTRY", knode, "ancestry:" + d["ancestry"])
        if d.get("body"):
            g.add("BodyType", "body:" + d["body"], d["body"], src, line_of(text, '"body"'))
            g.link("HAS_BODY", knode, "body:" + d["body"])
        if d.get("license"):
            g.link("LICENSED_AS", knode, licence_node(ctx, d["license"], src, line_of(text, '"license"')))
        if d.get("path"):
            mpath = "assets/" + d["path"]
            alt = f"assets/characters/kits/{kid}/{os.path.basename(d['path'])}"
            use = mpath if (ctx.root / mpath).exists() or not (ctx.root / alt).exists() else alt
            g.link("USES_MODEL", knode, ctx.file(use))
        for group, options in (d.get("groups") or {}).items():
            for o in options:
                oid = f"option:{kid}/{group}/{o['id']}"
                g.add("KitOption", oid, o.get("label", o["id"]), src, line_of(text, f'"id": "{o["id"]}"'),
                      option_id=o["id"], kit_id=kid, option_group=group, mesh_nodes=o.get("nodes", []),
                      weights=o.get("weights"))
                g.link("HAS_OPTION", knode, oid, option_group=group)
        for r in d.get("regions") or []:
            g.add("Region", "region:" + r, r, src, line_of(text, f'"{r}"'))
            g.link("HAS_REGION", knode, "region:" + r)
        for sname, s in (d.get("sockets") or {}).items():
            sid = f"socket:{kid}/{sname}"
            g.add("Socket", sid, sname, src, line_of(text, f'"{sname}"'), kit_id=kid, joint=s.get("joint"),
                  position=s.get("position"))
            g.link("HAS_SOCKET", knode, sid)
        for cat, slots in (d.get("slots") or {}).items():
            for s in slots:
                slid = f"slot:{cat}/{s}"
                g.add("Slot", slid, s, src, line_of(text, f'"{s}"'), category=cat)
                g.link("HAS_SLOT", knode, slid, category=cat)


def licence_node(ctx: Ctx, name: str, src: str, line: int | None) -> str:
    nid = "licence:" + slug(name)
    ctx.g.add("Licence", nid, name, src, line)
    return nid


def parse_hub_models(ctx: Ctx) -> None:
    path = ctx.root / "assets/hub/models/models.json"
    if not path.exists():
        return
    text, src = read(path), rel(ctx.root, path)
    for name, m in json.loads(text).items():
        if not isinstance(m, dict):
            continue
        proc = m.get("procedural") or {}
        glb = f"assets/hub/models/{name}.glb"
        aid = "asset:hub/" + name
        ctx.g.add("Asset", aid, name, src, line_of(text, f'"{name}": {{'), path=glb, kind="hub-model",
                  triangles=m.get("triangles"), procedural=bool(proc), on_disk=(ctx.root / glb).exists())
        if proc.get("script"):
            ctx.g.link("BUILT_BY", aid, ctx.file(proc["script"]))


# ---------------------------------------------------------------- decisions (ADRs)

ADR_REF = re.compile(r"ADR[ -](\d{4})|(?<![\w/])(\d{4})-[a-z0-9][a-z0-9-]*\.md")
RELATION_WORDS = [
    (re.compile(r"\bsuperseded by\b", re.I), "SUPERSEDED_BY"),
    (re.compile(r"\bsupersedes?\b", re.I), "SUPERSEDES"),
    (re.compile(r"\bamends?\b|\bamended by\b", re.I), "AMENDS"),
    (re.compile(r"\bextends?\b", re.I), "EXTENDS"),
    (re.compile(r"\bbuilds on\b|\bbuilding on\b", re.I), "BUILDS_ON"),
    (re.compile(r"\bfollow-up:", re.I), "FOLLOWED_BY"),
    (re.compile(r"\bfollows\b", re.I), "FOLLOWS"),
]
BACKTICK = re.compile(r"`([^`\n]+)`")
MD_LINK = re.compile(r"\]\(([^)\s]+)\)")


def normalise_status(text: str) -> str:
    t = text.strip().lower()
    for word in ("superseded", "rejected", "withdrawn", "retired", "accepted", "proposed", "implemented", "draft"):
        if t.startswith(word):
            return word
    for word in ("superseded", "rejected", "accepted", "proposed"):
        if word in t:
            return word
    return "other"


def mention_targets(ctx: Ctx) -> list[tuple[re.Pattern, str]]:
    """Names worth spotting in prose: class display names, kit ids and crate names."""
    out = []
    for c in ctx.g.by_label("Class"):
        if c.placeholder or c.props.get("fixture") or c.props.get("custom_only"):
            continue
        out.append((re.compile(r"\b" + re.escape(c.name) + r"s?\b"), c.id))
    for k in ctx.g.by_label("Kit"):
        out.append((re.compile(r"\b" + re.escape(k.name) + r"\b"), k.id))
    for crate in ctx.crates:
        out.append((re.compile(r"\b" + re.escape(crate).replace(r"\-", "[-_]") + r"\b"), ctx.component(crate)))
    return out


def link_paths(ctx: Ctx, nid: str, text: str, base_dir: str, etype: str, line_offset: int = 0,
               other_type: str | None = None, **props) -> None:
    """Edges from `nid` to every existing repository path the text names.

    With `other_type`, paths outside assets/ get that edge type instead
    (provenance covers assets but only cites the scripts that made them)."""
    for m in list(BACKTICK.finditer(text)) + list(MD_LINK.finditer(text)):
        is_link = m.re is MD_LINK
        token = m.group(1)
        if not is_link and "/" not in token and not re.search(r"\.(toml|json|md|rs|py|glb|wgsl|ts|mjs|sh)$", token):
            continue
        paths = ctx.resolve_path(token, base_dir if is_link else None)
        if not paths and not is_link and "/" not in token:
            paths = ctx.data_by_name().get(token, [])[:1] if len(ctx.data_by_name().get(token, [])) == 1 else []
        for path in paths:
            if path.startswith("docs/decisions/") and re.match(r"docs/decisions/\d{4}-", path):
                continue  # ADR links become ADR edges
            line = text.count("\n", 0, m.start()) + 1 + line_offset
            t = etype if other_type is None or path.startswith("assets/") else other_type
            ctx.g.link(t, nid, path_target(ctx, path), line=line, **props)


def path_target(ctx: Ctx, path: str) -> str:
    """The most specific node for a path: an icon, kit, hub model or the file itself."""
    m = re.match(r"assets/icons/spells/(.+)-(?:128|256)\.webp$", path)
    if m and "icon:" + m.group(1) in ctx.g.nodes:
        return "icon:" + m.group(1)
    m = re.match(r"assets/characters/kits/([^/]+)/", path)
    if m and "kit:" + m.group(1) in ctx.g.nodes:
        return "kit:" + m.group(1)
    for a in ctx.g.by_label("Asset"):
        if a.props.get("path") == path:
            return a.id
    return ctx.file(path)


def parse_adrs(ctx: Ctx) -> None:
    g = ctx.g
    ddir = ctx.root / "docs/decisions"
    paths = sorted(ddir.glob("[0-9][0-9][0-9][0-9]-*.md"))
    for path in paths:
        text, src = read(path), rel(ctx.root, path)
        num = path.name[:4]
        title_m = re.search(r"^#\s+(?:ADR\s+\d{4}:?\s*)?(.+)$", text, re.M)
        date_m = re.search(r"Date:\s*(\d{4}-\d{2}-\d{2})", text)
        status_m = re.search(r"\*\*Status:?\*\*:?\s*([^\n]+?)(?:\*\*|$)|\*\*Status:\s*([^*]+)\*\*", text, re.M)
        status = ""
        if status_m:
            status = (status_m.group(1) or status_m.group(2) or "").strip()
        else:
            sm = re.search(r"^Status:\s*(.+)$", text, re.M)
            status = sm.group(1).strip() if sm else ""
        g.add("ADR", "adr:" + num, title_m.group(1).strip() if title_m else path.stem, src, 1,
              number=int(num), title=title_m.group(1).strip() if title_m else path.stem,
              date=date_m.group(1) if date_m else None, status=normalise_status(status),
              status_text=status[:400], path=src)
    mentions = None
    for path in paths:
        text, src = read(path), rel(ctx.root, path)
        num = path.name[:4]
        nid = "adr:" + num
        if mentions is None:
            mentions = mention_targets(ctx)
        first_h2 = re.search(r"^## ", text, re.M)
        header = text[: first_h2.start()] if first_h2 else text
        typed: set[str] = set()
        # Header: relations by the nearest preceding keyword in the same sentence.
        for sentence in re.split(r"(?<=[.;])\s+|\n\n", header):
            events = []
            for rx, rtype in RELATION_WORDS:
                events += [(m.start(), "kw", rtype) for m in rx.finditer(sentence)]
            events += [(m.start(), "ref", m.group(1) or m.group(2)) for m in ADR_REF.finditer(sentence)]
            current = None
            for _, kind, val in sorted(events, key=lambda e: (e[0], e[1] != "kw")):
                if kind == "kw":
                    current = val
                    continue
                other = "adr:" + val
                if val == num or other not in g.nodes:
                    continue
                if current == "SUPERSEDED_BY":
                    g.link("SUPERSEDES", other, nid, where=f"{src} header")
                elif current == "FOLLOWED_BY":
                    g.link("FOLLOWS", other, nid, where=f"{src} header")
                elif current:
                    g.link(current, nid, other)
                else:
                    continue
                typed.add(val)
        for m in ADR_REF.finditer(text):
            val = m.group(1) or m.group(2)
            if val != num and val not in typed and "adr:" + val in g.nodes:
                g.link("REFERENCES", nid, "adr:" + val)
        # Files and systems it names, with the section each first appears in.
        sections = [(0, "header")] + [(m.start(), m.group(1).strip()) for m in re.finditer(r"^##+\s+(.+)$", text, re.M)]
        for i, (start, name) in enumerate(sections):
            end = sections[i + 1][0] if i + 1 < len(sections) else len(text)
            chunk = text[start:end]
            off = text.count("\n", 0, start)
            link_paths(ctx, nid, chunk, "docs/decisions", "GOVERNS", off, section=name[:60])
            for rx, target in mentions:
                if rx.search(chunk):
                    etype = "GOVERNS" if target.startswith("component:") else "MENTIONS"
                    g.link(etype, nid, target, section=name[:60])


# ---------------------------------------------------------------- asset provenance

UUID = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
TOOLS = [
    ("meshy", "Meshy", r"\bMeshy\b"),
    ("gemini", "Google Gemini", r"\bGemini\b"),
    ("agy", "agy (Gemini CLI)", r"`agy`|\bagy -p\b"),
    ("poly-haven", "Poly Haven", r"Poly Haven"),
    ("quaternius", "Quaternius", r"\bQuaternius\b"),
    ("blender", "Blender", r"\bBlender\b"),
    ("gltfpack", "gltfpack / meshoptimizer", r"gltfpack|meshoptimizer"),
    ("mpfb", "MakeHuman / MPFB", r"\bMPFB\b|\bMakeHuman\b"),
    ("mixamo", "Mixamo", r"\bMixamo\b"),
    ("pixabay", "Pixabay", r"\bPixabay\b"),
    ("claude", "Claude", r"\bClaude\b"),
]
LICENCES = [
    (r"\bCC0\b", "CC0"),
    (r"\bCC[- ]BY(?:[- ]SA)?(?:[- ]\d\.\d)?\b", None),
    (r"LicenseRef-[\w.-]+", None),
    (r"\bMIT\b", "MIT"),
    (r"Meshy[^.]{0,30}\((?:Pro|paid)[- ]plan\)|Meshy (?:Pro|paid)[- ]plan|Meshy paid-plan output", "Meshy paid plan"),
]
NEGATED = re.compile(r"\b(?:not|never|no|without)\b[^.;:]*$", re.I)
CREDIT_TOTAL = re.compile(r"(\d[\d,]*)\s+credits\s+(?:for\b|in all\b)")
CREDIT_UNIT = re.compile(r"(\d[\d,]*)\s+credits\s+(?:each\b|an image\b|a model\b|per\b)")
CREDIT_ANY = re.compile(r"(\d[\d,]*)\s+credits\b")


def bullets(body: str) -> list[str]:
    """Top-level list items (with their continuation lines) and paragraphs."""
    return [b for b in re.split(r"\n(?=- |\n)", body) if b.strip()]


def credits_of(body: str, tasks: int) -> tuple[int | None, str | None, list[str]]:
    """Meshy credits a provenance section states.

    Stated totals ("100 credits for the 25", "144 credits in all") are summed.
    Without one, a per-item price ("15 credits each", "4 credits an image")
    is multiplied by the task ids in the same bullet, else in the section,
    and the basis says so: an estimate, to check against the account."""
    flat = re.sub(r"\s+", " ", body)
    totals = [int(m.group(1).replace(",", "")) for m in CREDIT_TOTAL.finditer(flat)]
    phrases = [m.group(0) for m in CREDIT_ANY.finditer(flat)]
    if totals:
        return sum(totals), "stated totals", phrases
    for b in bullets(body):
        fb = re.sub(r"\s+", " ", b)
        m = CREDIT_UNIT.search(fb)
        n = len(set(UUID.findall(fb)))
        if m and n:
            unit = int(m.group(1).replace(",", ""))
            return unit * n, f"estimate: {unit} a task x {n} task ids in its bullet", phrases
    units = [int(m.group(1).replace(",", "")) for m in CREDIT_UNIT.finditer(flat)]
    if units and tasks:
        return units[0] * tasks, f"estimate: {units[0]} a task x {tasks} task ids in the section", phrases
    plain = [int(m.group(1).replace(",", "")) for m in CREDIT_ANY.finditer(flat)]
    if plain:
        return sum(plain), "stated", phrases
    return None, None, phrases


def parse_provenance(ctx: Ctx) -> None:
    """The `## ` sections of assets/README.md (an index) and of the topic files in assets/provenance/."""
    for path in [ctx.root / "assets/README.md", *sorted((ctx.root / "assets/provenance").glob("*.md"))]:
        if path.exists():
            parse_provenance_file(ctx, path)


def parse_provenance_file(ctx: Ctx, path: Path) -> None:
    g = ctx.g
    text, src = read(path), rel(ctx.root, path)
    heads = list(re.finditer(r"^## (.+)$", text, re.M))
    hub_models = {n.name for n in g.by_label("Asset") if n.props.get("kind") == "hub-model"}
    options = {}
    for o in g.by_label("KitOption"):
        options.setdefault(o.props["option_id"], []).append(o.id)
    for i, h in enumerate(heads):
        start, end = h.start(), heads[i + 1].start() if i + 1 < len(heads) else len(text)
        body = text[h.end(): end]
        title = h.group(1).strip()
        line = text.count("\n", 0, start) + 1
        dm = re.search(r"\((\d{4}-\d{2}-\d{2})", title)
        name = re.sub(r"\s*\(\d{4}-\d{2}-\d{2}[^)]*\)\s*$", "", title)
        pid = f"prov:{slug(name)}-{dm.group(1) if dm else line}"
        task_ids = list(dict.fromkeys(UUID.findall(body)))
        credits, basis, phrases = credits_of(body, len(task_ids))
        status_m = re.search(r"\*\*Status:\*\*\s*([^\n]+(?:\n(?!\s*-|\s*$)[^\n]+)*)", body)
        retired = bool(re.search(r"\*\*Retired\b", body))
        flat = re.sub(r"\s+", " ", body)
        licences = []
        for rx, fixed in LICENCES:
            for m in re.finditer(rx, flat):
                lic = fixed or m.group(0)
                if lic not in licences:
                    licences.append(lic)
        # A tool counts when the section names it other than in a negation
        # ("not with `agy` or the Gemini web app").
        tools = []
        for tid, tname, rx in TOOLS:
            hits = [m for m in re.finditer(rx, flat) if not NEGATED.search(flat[max(0, m.start() - 60): m.start()])]
            if hits:
                tools.append((tid, tname, len(hits)))
        g.add("Provenance", pid, name, src, line, title=title, date=dm.group(1) if dm else None,
              credits=credits, credits_basis=basis, credit_phrases=phrases, meshy_tasks=len(task_ids),
              tools=[t[0] for t in tools], licences=licences, retired=retired,
              status=re.sub(r"\s+", " ", status_m.group(1)).strip()[:300] if status_m else None)
        for tid, tname, hits in tools:
            g.add("Tool", "tool:" + tid, tname, src, None)
            g.link("USED_TOOL", pid, "tool:" + tid, mentions=hits)
        for lic in licences:
            g.link("LICENSED_AS", pid, licence_node(ctx, lic, src, line))
        for m in ADR_REF.finditer(body):
            val = m.group(1) or m.group(2)
            if "adr:" + val in g.nodes:
                g.link("CITES", pid, "adr:" + val)
        link_paths(ctx, pid, body, os.path.dirname(src), "COVERS", line - 1, other_type="CITES_FILE")
        for m in BACKTICK.finditer(body):
            tok = m.group(1).strip()
            if tok in hub_models:
                g.link("COVERS", pid, "asset:hub/" + tok)
            for oid in options.get(tok, []):
                g.link("COVERS", pid, oid)
        for uuid in task_ids:
            pos = body.find(uuid)
            tline = line + body.count("\n", 0, pos)
            before = body[max(0, pos - 80): pos]
            named = re.search(r"`([\w.-]+)`\s*`?$", before)
            label = named.group(1) if named else None
            if not label:
                words = re.search(r"([A-Za-z][A-Za-z' -]{2,40}?)\s*`?$", re.sub(r"\s+", " ", before))
                label = words.group(1).strip() if words else None
                if label and re.fullmatch(r"(?:\w+ )*tasks?|and|or|the", label, re.I):
                    titled = re.search(r"([A-Z][\w' -]{2,40}), (?:Meshy )?task\s*`?$", re.sub(r"\s+", " ", before))
                    label = titled.group(1).strip() if titled else None
            mid = "meshy-task:" + uuid
            g.add("MeshyTask", mid, label or uuid, src, tline, task_id=uuid, task_label=label,
                  context=re.sub(r"\s+", " ", body[max(0, pos - 160): pos + 40]).strip())
            g.link("MESHY_TASK", pid, mid)
            if label and "icon:" + label not in g.nodes and "icon:" + slug(label) in g.nodes:
                label = slug(label)  # "Trade Ground, task ..." names the icon by its title
            if label and "icon:" + label in g.nodes:
                g.link("PRODUCED", mid, "icon:" + label)
            elif label and label in hub_models:
                g.link("PRODUCED", mid, "asset:hub/" + label)


# ---------------------------------------------------------------- planning checkboxes and class docs

# Folders whose Markdown files may hold checkboxes (not their subfolders).
TASK_DIRS = ["planning", "planning/backlog", "planning/iteration-log", "docs", "docs/abilities", "docs/browser",
             "docs/protocol", "docs/scenarios", "docs/ui-review"]
CHECKBOX = re.compile(r"^(\s*)- \[([ xX])\]\s+(.*)$")


def parse_tasks(ctx: Ctx) -> None:
    g = ctx.g
    mentions = mention_targets(ctx)
    files = [p for folder in TASK_DIRS for p in sorted((ctx.root / folder).glob("*.md"))]
    for path in files:
        text, src = read(path), rel(ctx.root, path)
        lines = text.splitlines()
        section = None
        i = 0
        while i < len(lines):
            line = lines[i]
            hm = re.match(r"^(#+)\s+(.+)$", line)
            if hm:
                section = hm.group(2).strip()
            m = CHECKBOX.match(line)
            if not m:
                i += 1
                continue
            indent = len(m.group(1))
            body = [m.group(3)]
            j = i + 1
            while j < len(lines) and lines[j].strip() and not CHECKBOX.match(lines[j]) \
                    and len(lines[j]) - len(lines[j].lstrip()) > indent and not lines[j].lstrip().startswith("#"):
                body.append(lines[j].strip())
                j += 1
            full = " ".join(body)
            first = re.sub(r"\*\*", "", m.group(3)).strip()
            tid = f"task:{src}:{i + 1}"
            g.add("Task", tid, first[:140], src, i + 1, done=m.group(2) != " ", section=section,
                  text=full[:2000], doc=src)
            for am in ADR_REF.finditer(full):
                val = am.group(1) or am.group(2)
                if "adr:" + val in g.nodes:
                    g.link("MENTIONS", tid, "adr:" + val)
            for rx, target in mentions:
                if rx.search(full):
                    g.link("MENTIONS", tid, target)
            link_paths(ctx, tid, full, os.path.dirname(src), "MENTIONS", i)
            i = j


def parse_class_docs(ctx: Ctx) -> None:
    for c in ctx.g.by_label("Class"):
        doc = f"docs/classes/{c.props.get('class_id', c.name)}.md"
        if (ctx.root / doc).exists():
            ctx.g.link("DOCUMENTED_IN", c.id, ctx.file(doc))


# ---------------------------------------------------------------- data files -> code that loads them

CODE_GLOBS = [
    ("crates", ("*.rs",)),
    ("scripts", ("*.py", "*.sh", "*.mjs")),
    ("web/src", ("*.ts", "*.tsx", "*.js", "*.mjs")),
]
STRING = re.compile(r"\"([^\"\n]{4,240})\"|'([^'\n]{4,240})'")


def code_files(root: Path) -> list[Path]:
    out = []
    for base, pats in CODE_GLOBS:
        b = root / base
        if not b.is_dir():
            continue
        for dirpath, dirnames, filenames in os.walk(b):
            dirnames[:] = [d for d in dirnames if d not in ("target", "node_modules", "__pycache__", "game_graph", "pkg")]
            for f in filenames:
                if any(Path(f).match(p) for p in pats):
                    out.append(Path(dirpath) / f)
    return sorted(out)


def data_files(root: Path) -> list[str]:
    out = []
    for base in ("assets/data", "assets/hub", "assets/icons", "assets/characters/kits", "assets/maps", "assets/props"):
        b = root / base
        if not b.is_dir():
            continue
        for dirpath, dirnames, filenames in os.walk(b):
            dirnames[:] = [d for d in dirnames if d not in ("source", "textures")]
            for f in filenames:
                if f.endswith((".toml", ".json")):
                    out.append(rel(root, Path(dirpath) / f))
    for extra in ("assets/lighting.json", "docs/palette.json", "assets/hub/textures/buildings/sets.json"):
        if (root / extra).exists():
            out.append(extra)
    return sorted(set(out))


def parse_loaders(ctx: Ctx) -> None:
    g = ctx.g
    targets: dict[str, list[str]] = {}  # basename -> data paths
    for p in data_files(ctx.root):
        targets.setdefault(os.path.basename(p), []).append(p)
    visuals = [p for p in data_files(ctx.root) if p.startswith(VISUALS)]
    for path in code_files(ctx.root):
        src = rel(ctx.root, path)
        text = read(path)
        m = re.match(r"crates/([^/]+)/", src)
        owner = ctx.component(m.group(1)) if m and m.group(1) in ctx.crates else None
        for sm in STRING.finditer(text):
            lit = (sm.group(1) or sm.group(2)).replace("\\", "/")
            base = os.path.basename(lit)
            if lit.rstrip("/").endswith(VISUALS.rstrip("/")):  # the folder: all its files
                line = text.count("\n", 0, sm.start()) + 1
                for data in visuals:
                    g.link("LOADED_BY", ctx.file(data), owner or ctx.file(src), via=src, line=line, how="path")
            if base not in targets:
                continue
            for data in targets[base]:
                tail = data[len("assets/"):] if data.startswith("assets/") else data
                norm = os.path.normpath(os.path.join(os.path.dirname(src), lit)) if lit.startswith("..") else None
                if norm == data or lit == data or lit.endswith("/" + tail) or lit == tail:
                    how = "embed" if re.search(r"include_(str|bytes)!\s*\($", text[max(0, sm.start() - 20): sm.start()]) else "path"
                    line = text.count("\n", 0, sm.start()) + 1
                    dnode = ctx.file(data)
                    g.link("LOADED_BY", dnode, owner or ctx.file(src), via=src, line=line, how=how)


# ---------------------------------------------------------------- build


def build(root: Path) -> Graph:
    root = Path(root).resolve()
    ctx = Ctx(root)
    for crate in ctx.crates:
        ctx.component(crate)
    swatches = parse_palette(ctx)
    parse_combat(ctx)
    parse_classes(ctx)
    parse_bots(ctx)
    parse_icons(ctx)
    parse_visuals(ctx, swatches)
    parse_kits(ctx)
    parse_hub_models(ctx)
    parse_adrs(ctx)
    parse_provenance(ctx)
    parse_tasks(ctx)
    parse_class_docs(ctx)
    parse_loaders(ctx)
    # Every defined node points at the file it was read from (impact of editing a file).
    g = ctx.g
    for n in list(g.nodes.values()):
        if n.label in ("File", "Tool", "Licence", "Component") or n.placeholder or not n.source:
            continue
        g.link("DEFINED_IN", n.id, ctx.file(n.source), line=n.line)
    return g
