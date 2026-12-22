"""The game graph in LadybugDB: build, freshness, and read-only queries.

The graph file lives under the checkout's gitignored `target/game-graph/`
(`graph.lbug` and `meta.json`, the sources' fingerprints). Every entry point
calls `ensure_fresh` first: if any source changed it rebuilds the whole graph
(about a second) into a new file and swaps it in, under a file lock so
concurrent sessions do not build twice.

Each node label is a node table with `id` (primary key), `name`, `source`,
`line`, `placeholder` and `props` (every property as JSON), plus one typed
column per scalar property (and STRING[] for lists of strings). Each edge type
is a relationship table over the label pairs it joins, with `props` and typed
columns the same way.
"""
from __future__ import annotations

import fcntl
import json
import os
import time
from contextlib import contextmanager
from pathlib import Path

from . import GENERATOR_VERSION, parse, sources
from .guard import check_read_only

try:
    import ladybug as lb
except ImportError:  # the parsers and the guard work without it
    lb = None

# Words LadybugDB will not take as a property name (probed on 0.23.1).
RESERVED = {
    "group", "order", "end", "exists", "desc", "in", "all", "union", "where", "case", "when", "then",
    "else", "on", "index", "table", "column", "starts", "ends", "shortest", "profile", "macro", "with",
    "create", "distinct", "optional", "unwind", "and", "or", "not", "xor", "null", "true", "false", "asc",
    "ascending", "descending", "install", "any", "single", "none", "cast",
}
BASE_COLUMNS = [("id", "STRING"), ("name", "STRING"), ("source", "STRING"), ("line", "INT64"),
                ("placeholder", "BOOLEAN"), ("props", "STRING")]
MAX_ROWS = 500


def default_dir(root: Path) -> Path:
    return Path(root) / "target" / "game-graph"


def need_ladybug() -> None:
    if lb is None:
        raise RuntimeError("the `ladybug` package is not installed; run scripts/kg (it brings its own via uv)")


# ---------------------------------------------------------------- schema and write


def column_name(key: str, taken: set[str]) -> str:
    return key + "_" if key.lower() in RESERVED or key in taken else key


def infer_columns(dicts: list[dict], taken: set[str] = frozenset({"props"})) -> list[tuple[str, str, str]]:
    """(property key, column name, type) for each property with one scalar type."""
    kinds: dict[str, set] = {}
    for d in dicts:
        for k, v in d.items():
            if v is None:
                continue
            if isinstance(v, bool):
                t = "BOOLEAN"
            elif isinstance(v, int):
                t = "INT64"
            elif isinstance(v, float):
                t = "DOUBLE"
            elif isinstance(v, str):
                t = "STRING"
            elif isinstance(v, list) and all(isinstance(x, str) for x in v):
                t = "STRING[]"
            else:
                t = "JSON"
            kinds.setdefault(k, set()).add(t)
    out = []
    for k, ts in sorted(kinds.items()):
        if ts == {"INT64", "DOUBLE"}:
            ts = {"DOUBLE"}
        if len(ts) == 1 and "JSON" not in ts:
            out.append((k, column_name(k, taken), ts.pop()))
    return out


def setter(col: str, t: str) -> str:
    """`col: r.col`, cast: UNWIND infers a field's type from early rows, where it may be null."""
    return f"{col}: r.{col}" if t == "STRING" else f"{col}: CAST(r.{col} AS {t})"


def cast_value(v, t):
    if v is None:
        return None
    if t == "DOUBLE":
        return float(v)
    if t == "STRING[]":
        return list(v)
    return v


def write_db(graph, path: Path) -> None:
    need_ladybug()
    db = lb.Database(str(path))
    conn = lb.Connection(db)
    labels: dict[str, list] = {}
    for n in graph.nodes.values():
        labels.setdefault(n.label, []).append(n)
    node_label = {n.id: n.label for n in graph.nodes.values()}
    for label, nodes in sorted(labels.items()):
        cols = infer_columns([n.props for n in nodes], {c for c, _ in BASE_COLUMNS})
        ddl = ", ".join(f"{c} {t}" for c, t in BASE_COLUMNS) + "".join(f", {c} {t}" for _, c, t in cols)
        conn.execute(f"CREATE NODE TABLE {label}({ddl}, PRIMARY KEY(id))")
        rows = []
        for n in nodes:
            row = {"id": n.id, "name": n.name, "source": n.source, "line": n.line, "placeholder": n.placeholder,
                   "props": json.dumps(n.props, sort_keys=True, default=str)}
            for k, c, t in cols:
                row[c] = cast_value(n.props.get(k), t)
            rows.append(row)
        sets = ", ".join(setter(c, t) for c, t in BASE_COLUMNS) + "".join(", " + setter(c, t) for _, c, t in cols)
        for i in range(0, len(rows), 2000):
            conn.execute(f"UNWIND $rows AS r CREATE (:{label} {{{sets}}})", {"rows": rows[i:i + 2000]})
    by_type: dict[str, list] = {}
    for e in graph.edges:
        by_type.setdefault(e.type, []).append(e)
    for etype, edges in sorted(by_type.items()):
        pairs = sorted({(node_label[e.src], node_label[e.dst]) for e in edges})
        cols = infer_columns([e.props for e in edges])
        ddl = ", ".join(f"FROM {a} TO {b}" for a, b in pairs) + ", props STRING" + "".join(f", {c} {t}" for _, c, t in cols)
        conn.execute(f"CREATE REL TABLE {etype}({ddl})")
        sets = "props: r.props" + "".join(", " + setter(c, t) for _, c, t in cols)
        for a, b in pairs:
            rows = []
            for e in edges:
                if node_label[e.src] == a and node_label[e.dst] == b:
                    row = {"src": e.src, "dst": e.dst, "props": json.dumps(e.props, sort_keys=True, default=str)}
                    for k, c, t in cols:
                        row[c] = cast_value(e.props.get(k), t)
                    rows.append(row)
            for i in range(0, len(rows), 2000):
                conn.execute(
                    f"UNWIND $rows AS r MATCH (a:{a} {{id: r.src}}), (b:{b} {{id: r.dst}}) CREATE (a)-[:{etype} {{{sets}}}]->(b)",
                    {"rows": rows[i:i + 2000]})
    conn.close()
    db.close()


# ---------------------------------------------------------------- freshness


@contextmanager
def locked(db_dir: Path):
    db_dir.mkdir(parents=True, exist_ok=True)
    with open(db_dir / ".lock", "w") as fh:
        fcntl.flock(fh, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(fh, fcntl.LOCK_UN)


def read_meta(db_dir: Path) -> dict:
    try:
        return json.loads((db_dir / "meta.json").read_text())
    except (OSError, ValueError):
        return {}


def ensure_fresh(root: Path, db_dir: Path | None = None, force: bool = False) -> dict:
    """Rebuild the graph if a source (or the generator) changed. Returns the build meta
    plus `rebuilt` and `check_seconds`."""
    root = Path(root).resolve()
    db_dir = Path(db_dir) if db_dir else default_dir(root)
    t0 = time.perf_counter()
    with locked(db_dir):
        meta = read_meta(db_dir)
        gen = sources.generator_digest()
        changed, snap = sources.changes(root, meta.get("sources", {}))
        stale = force or not (db_dir / "graph.lbug").exists() or meta.get("generator") != gen \
            or meta.get("version") != GENERATOR_VERSION or bool(changed)
        if not stale:
            if snap != meta.get("sources"):
                meta["sources"] = snap  # touched, unchanged files
                (db_dir / "meta.json").write_text(json.dumps(meta))
            meta.update(rebuilt=False, check_seconds=round(time.perf_counter() - t0, 3))
            return meta
        need_ladybug()
        t1 = time.perf_counter()
        graph = parse.build(root)
        t2 = time.perf_counter()
        tmp = db_dir / f"graph.lbug.tmp-{os.getpid()}"
        for p in db_dir.glob("graph.lbug.tmp-*"):
            p.unlink()
        try:
            write_db(graph, tmp)
            os.replace(tmp, db_dir / "graph.lbug")
        finally:
            if tmp.exists():
                tmp.unlink()
        for extra in db_dir.glob("graph.lbug.tmp-*"):
            extra.unlink()
        nodes, edges = graph.counts()
        meta = {
            "version": GENERATOR_VERSION, "generator": gen, "root": str(root),
            "built_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "parse_seconds": round(t2 - t1, 3),
            "write_seconds": round(time.perf_counter() - t2, 3), "nodes": nodes, "edges": edges,
            "changed": changed[:50], "sources": snapshot(root) if not snap else snap,
        }
        (db_dir / "meta.json").write_text(json.dumps(meta))
        meta.update(rebuilt=True, check_seconds=round(time.perf_counter() - t0, 3))
        return meta


# ---------------------------------------------------------------- reading


class GameGraph:
    """Read-only access to a checkout's game graph; rebuilds first if stale."""

    def __init__(self, root: Path, db_dir: Path | None = None, check: bool = True):
        need_ladybug()
        self.root = Path(root).resolve()
        self.db_dir = Path(db_dir) if db_dir else default_dir(self.root)
        self.meta = ensure_fresh(self.root, self.db_dir) if check else read_meta(self.db_dir)
        self.db = lb.Database(str(self.db_dir / "graph.lbug"), read_only=True)
        self.conn = lb.Connection(self.db)

    def close(self) -> None:
        self.conn.close()
        self.db.close()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def rows(self, cypher: str, params: dict | None = None, limit: int = MAX_ROWS) -> dict:
        res = self.conn.execute(cypher, params or {})
        cols = res.get_column_names()
        out = []
        while res.has_next() and len(out) < limit:
            out.append([clean(v) for v in res.get_next()])
        truncated = res.has_next()
        return {"columns": cols, "rows": out, "truncated": truncated}

    def query(self, cypher: str, params: dict | None = None, limit: int = MAX_ROWS) -> dict:
        check_read_only(cypher)
        return self.rows(cypher, params, limit)

    def node(self, nid: str) -> dict | None:
        r = self.rows("MATCH (n {id: $id}) RETURN label(n), n.id, n.name, n.source, n.line, n.placeholder, n.props",
                      {"id": nid}, 1)["rows"]
        if not r:
            return None
        label, i, name, source, line, ph, props = r[0]
        return {"id": i, "label": label, "name": name, "source": source, "line": line, "placeholder": ph,
                "props": json.loads(props or "{}")}

    def resolve(self, ref: str) -> str | None:
        """An exact id, else the single best name match."""
        if self.node(ref):
            return ref
        hits = self.find(ref, limit=5)
        return hits[0]["id"] if hits else None

    def find(self, text: str, label: str | None = None, limit: int = 25) -> list[dict]:
        q = text.lower().strip()
        where = "(lower(n.name) CONTAINS $q OR lower(n.id) CONTAINS $q)"
        if label:
            where += " AND label(n) = $label"
        r = self.rows(f"MATCH (n) WHERE {where} RETURN label(n), n.id, n.name, n.source, n.line, n.placeholder LIMIT 400",
                      {"q": q, "label": label} if label else {"q": q}, 400)["rows"]

        def rank(row):
            name, nid = row[2].lower(), row[1].lower()
            return (0 if name == q or nid.split(":", 1)[-1] == q else 1 if name.startswith(q) else 2, len(name), nid)

        r.sort(key=rank)
        return [{"label": a, "id": b, "name": c, "source": d, "line": e, "placeholder": f} for a, b, c, d, e, f in r[:limit]]

    def links(self, nid: str, edge_type: str | None = None, limit: int = 200) -> dict:
        node = self.node(nid)
        if node is None:
            return {"error": f"no node with id {nid!r}; use kg_find"}
        filt = " AND label(e) = $t" if edge_type else ""
        params = {"id": nid, "t": edge_type} if edge_type else {"id": nid}
        out = self.rows(f"MATCH (n {{id: $id}})-[e]->(m) WHERE true{filt} RETURN label(e), e.props, label(m), m.id, m.name "
                        f"ORDER BY label(e), m.id LIMIT {limit}", params, limit)["rows"]
        inc = self.rows(f"MATCH (n {{id: $id}})<-[e]-(m) WHERE true{filt} RETURN label(e), e.props, label(m), m.id, m.name "
                        f"ORDER BY label(e), m.id LIMIT {limit}", params, limit)["rows"]
        fmt = lambda rows, d: [{"edge": t, "dir": d, "props": json.loads(p or "{}"), "label": l, "id": i, "name": nm}
                               for t, p, l, i, nm in rows]
        return {"node": node, "out": fmt(out, "out"), "in": fmt(inc, "in")}

    def path(self, a: str, b: str, max_hops: int = 8, via_files: bool = False) -> dict:
        ia, ib = self.resolve(a), self.resolve(b)
        if not ia or not ib:
            return {"error": f"cannot resolve {a if not ia else b!r}; use kg_find"}
        hops = max(1, min(int(max_hops), 12))
        filt = "" if via_files else " (r, n | WHERE label(r) <> 'DEFINED_IN')"
        r = self.rows(f"MATCH p = (a {{id: $a}})-[* SHORTEST 1..{hops}{filt}]-(b {{id: $b}}) "
                      "RETURN list_transform(nodes(p), x -> [label(x), x.id, x.name]), "
                      "list_transform(rels(p), x -> label(x)) LIMIT 1", {"a": ia, "b": ib}, 1)["rows"]
        if not r:
            return {"from": ia, "to": ib, "path": None, "note": f"no path within {hops} hops"
                    + ("" if via_files else " (DEFINED_IN edges skipped; try via_files)")}
        nodes, rels = r[0]
        steps = []
        for i, (label, nid, name) in enumerate(nodes):
            steps.append({"label": label, "id": nid, "name": name})
            if i < len(rels):
                fwd = self.rows("MATCH (a {id: $a})-[e]->(b {id: $b}) WHERE label(e) = $t RETURN count(*)",
                                {"a": nid, "b": nodes[i + 1][1], "t": rels[i]}, 1)["rows"][0][0]
                steps.append({"edge": rels[i], "dir": "->" if fwd else "<-"})
        return {"from": ia, "to": ib, "hops": len(rels), "path": steps}

    def stats(self) -> dict:
        m = self.meta
        return {"root": str(self.root), "graph": str(self.db_dir / "graph.lbug"), "built_at": m.get("built_at"),
                "rebuilt_now": m.get("rebuilt"), "check_seconds": m.get("check_seconds"),
                "parse_seconds": m.get("parse_seconds"), "write_seconds": m.get("write_seconds"),
                "sources": len(m.get("sources", {})), "nodes": m.get("nodes"), "edges": m.get("edges"),
                "node_total": sum((m.get("nodes") or {}).values()), "edge_total": sum((m.get("edges") or {}).values())}

    def schema(self) -> dict:
        tables = self.rows("CALL show_tables() RETURN name, type")["rows"]
        out = {}
        for name, typ in tables:
            cols = self.rows(f"CALL table_info('{name}') RETURN *")["rows"]
            out[name] = {"type": typ, "columns": [f"{c[1]} {c[2]}" for c in cols]}
        return out

    def export(self) -> dict:
        """Every node and edge, for the dashboard."""
        nodes = self.rows("MATCH (n) RETURN label(n), n.id, n.name, n.source, n.line, n.placeholder, n.props",
                          limit=10 ** 7)["rows"]
        edges = self.rows("MATCH (a)-[e]->(b) RETURN label(e), a.id, b.id, e.props", limit=10 ** 7)["rows"]
        return {
            "meta": self.stats(),
            "nodes": [{"label": l, "id": i, "name": n, "source": s, "line": ln, "placeholder": ph,
                       "props": json.loads(p or "{}")} for l, i, n, s, ln, ph, p in nodes],
            "edges": [{"type": t, "src": a, "dst": b, "props": json.loads(p or "{}")} for t, a, b, p in edges],
        }


def clean(v):
    """JSON-friendly values: nodes and edges without internal ids."""
    if isinstance(v, dict):
        if "_LABEL" in v:
            d = {k: clean(x) for k, x in v.items() if not k.startswith("_")}
            d["label"] = v["_LABEL"]
            if isinstance(d.get("props"), str):
                d["props"] = json.loads(d["props"] or "{}")
            return d
        return {k: clean(x) for k, x in v.items()}
    if isinstance(v, list):
        return [clean(x) for x in v]
    if isinstance(v, (str, int, float, bool)) or v is None:
        return v
    return str(v)
