"""`scripts/kg`: the game graph from the command line.

    scripts/kg find sundering [--label Ability]
    scripts/kg links ability:riftcaller/sundering_lance
    scripts/kg path class:riftcaller adr:0122
    scripts/kg query "MATCH (c:Class)-[:HAS_ABILITY]->(a:Ability) RETURN c.name, count(a)"
    scripts/kg stats [--schema] | rebuild | export | mcp

Every command checks the sources first and rebuilds the graph if one changed.
`--root` picks another checkout; `--db` another graph folder (default
<root>/target/game-graph).
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from .store import GameGraph, ensure_fresh
from .guard import WriteRefused

DEFAULT_ROOT = Path(__file__).resolve().parents[2]


def table(res: dict) -> str:
    cols, rows = res["columns"], res["rows"]
    cell = lambda v: v if isinstance(v, str) else json.dumps(v, default=str)
    grid = [cols] + [[cell(v) for v in r] for r in rows]
    widths = [min(60, max(len(str(r[i])) for r in grid)) for i in range(len(cols))]
    lines = []
    for j, r in enumerate(grid):
        lines.append("  ".join(str(v)[:60].ljust(widths[i]) for i, v in enumerate(r)).rstrip())
        if j == 0:
            lines.append("  ".join("-" * w for w in widths))
    lines.append(f"({len(rows)} row{'s' if len(rows) != 1 else ''}{', truncated' if res['truncated'] else ''})")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="scripts/kg", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", type=Path, default=DEFAULT_ROOT, help="checkout to read (default: this one)")
    ap.add_argument("--db", type=Path, default=None, help="graph folder (default: <root>/target/game-graph)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("find"); p.add_argument("text"); p.add_argument("--label"); p.add_argument("--limit", type=int, default=25)
    p = sub.add_parser("links"); p.add_argument("id"); p.add_argument("--type", dest="edge_type")
    p = sub.add_parser("path"); p.add_argument("a"); p.add_argument("b"); p.add_argument("--max-hops", type=int, default=8)
    p.add_argument("--via-files", action="store_true")
    p = sub.add_parser("query"); p.add_argument("cypher"); p.add_argument("--json", action="store_true")
    p.add_argument("--limit", type=int, default=500)
    p = sub.add_parser("stats"); p.add_argument("--schema", action="store_true")
    sub.add_parser("rebuild")
    sub.add_parser("export")
    sub.add_parser("mcp")
    a = ap.parse_args(argv)
    root = a.root.resolve()
    if a.cmd == "mcp":
        from .mcp_server import serve
        serve(root, a.db)
        return 0
    if a.cmd == "rebuild":
        meta = ensure_fresh(root, a.db, force=True)
        print(json.dumps({k: meta[k] for k in ("built_at", "check_seconds", "parse_seconds", "write_seconds", "nodes", "edges")}, indent=1))
        return 0
    try:
        with GameGraph(root, a.db) as g:
            if a.cmd == "find":
                out = g.find(a.text, a.label, a.limit)
                for m in out:
                    print(f"{m['label']:<11} {m['id']:<52} {m['name'][:50]:<50} {m['source']}:{m['line'] or ''}")
                if not out:
                    print("(no match)")
            elif a.cmd == "links":
                print(json.dumps(g.links(a.id, a.edge_type), indent=1, default=str))
            elif a.cmd == "path":
                print(json.dumps(g.path(a.a, a.b, a.max_hops, a.via_files), indent=1))
            elif a.cmd == "query":
                res = g.query(a.cypher, limit=a.limit)
                print(json.dumps(res, indent=1, default=str) if a.json else table(res))
            elif a.cmd == "stats":
                out = g.stats()
                if a.schema:
                    out["schema"] = g.schema()
                print(json.dumps(out, indent=1))
            elif a.cmd == "export":
                json.dump(g.export(), sys.stdout, default=str)
    except WriteRefused as e:
        print(f"refused: {e}", file=sys.stderr)
        return 2
    except RuntimeError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 0
