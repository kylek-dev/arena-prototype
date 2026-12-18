"""A small stdio MCP server for the game graph (newline-delimited JSON-RPC 2.0).

Standard library plus `ladybug`; no MCP SDK. Each tool call checks the
sources first (rebuilding the graph if one changed) and opens the graph
read-only, so answers always match the checkout.
"""
from __future__ import annotations

import json
import sys
import traceback
from pathlib import Path

from . import GENERATOR_VERSION
from .guard import WriteRefused
from .store import GameGraph

INSTRUCTIONS = (
    "Pitborn's game knowledge graph, generated from the repository's own files (class and bot data, "
    "visuals.toml, icons, character kits, ADRs, assets/README.md provenance, planning checkboxes, and "
    "which code loads which data file). Use it to see what exists, how things connect, where an asset "
    "came from, and what a change would touch; then read the source file and line it names before "
    "relying on a detail. Read-only: facts live in the source files, so edit those, never the graph. "
    "Start with kg_find, then kg_links; kg_query takes read-only Cypher (kg_stats lists labels and edge types)."
)

TOOLS = [
    {
        "name": "kg_find",
        "description": "Search game graph nodes by name or id (case-insensitive substring), best matches first. "
                       "Labels include Class, Ability, Passive, Icon, VfxLook, Emitter, School, Swatch, Bot, Unit, "
                       "Kit, KitOption, ADR, Provenance, MeshyTask, Asset, File, Component, Task.",
        "inputSchema": {"type": "object", "properties": {
            "text": {"type": "string", "description": "Text to look for, e.g. 'sundering' or 'visuals.toml'"},
            "label": {"type": "string", "description": "Only this node label, e.g. 'Ability'"},
            "limit": {"type": "integer", "default": 25}}, "required": ["text"]},
    },
    {
        "name": "kg_links",
        "description": "A node's facts (source file and line, properties) and its neighbours, with edge types and "
                       "directions. Pass a node id from kg_find (e.g. 'ability:riftcaller/sundering_lance').",
        "inputSchema": {"type": "object", "properties": {
            "id": {"type": "string"}, "edge_type": {"type": "string", "description": "Only this edge type"},
            "limit": {"type": "integer", "default": 200}}, "required": ["id"]},
    },
    {
        "name": "kg_path",
        "description": "Shortest path between two nodes (ids, or names resolved to the best match). Skips "
                       "DEFINED_IN (node -> its file) edges unless via_files is true.",
        "inputSchema": {"type": "object", "properties": {
            "from": {"type": "string"}, "to": {"type": "string"},
            "max_hops": {"type": "integer", "default": 8}, "via_files": {"type": "boolean", "default": False}},
            "required": ["from", "to"]},
    },
    {
        "name": "kg_query",
        "description": "Run one read-only Cypher query (LadybugDB dialect; writes, COPY/LOAD and most CALLs are "
                       "refused). Every node has id, name, source, line, placeholder, props (JSON) plus typed "
                       "property columns; use kg_stats with schema=true for the columns. Example: MATCH (c:Class)"
                       "-[:HAS_ABILITY]->(a:Ability) WHERE a.vfx_id IS NULL RETURN c.name, a.name",
        "inputSchema": {"type": "object", "properties": {
            "cypher": {"type": "string"}, "params": {"type": "object", "description": "Query parameters ($name)"},
            "limit": {"type": "integer", "default": 200}}, "required": ["cypher"]},
    },
    {
        "name": "kg_stats",
        "description": "Node counts by label, edge counts by type, build time and freshness; with schema=true also "
                       "every table's columns.",
        "inputSchema": {"type": "object", "properties": {"schema": {"type": "boolean", "default": False}}},
    },
]


class Server:
    def __init__(self, root: Path, db_dir: Path | None = None):
        self.root = Path(root)
        self.db_dir = db_dir

    def call(self, name: str, args: dict) -> dict:
        with GameGraph(self.root, self.db_dir) as g:
            if name == "kg_find":
                return {"matches": g.find(args["text"], args.get("label"), int(args.get("limit", 25)))}
            if name == "kg_links":
                return g.links(args["id"], args.get("edge_type"), int(args.get("limit", 200)))
            if name == "kg_path":
                return g.path(args["from"], args["to"], int(args.get("max_hops", 8)), bool(args.get("via_files", False)))
            if name == "kg_query":
                return g.query(args["cypher"], args.get("params") or {}, min(int(args.get("limit", 200)), 2000))
            if name == "kg_stats":
                out = g.stats()
                if args.get("schema"):
                    out["schema"] = g.schema()
                return out
        raise KeyError(f"unknown tool {name}")

    def handle(self, msg: dict) -> dict | None:
        method, mid = msg.get("method"), msg.get("id")
        if mid is None:
            return None  # a notification (initialized, cancelled)
        try:
            if method == "initialize":
                version = (msg.get("params") or {}).get("protocolVersion") or "2025-06-18"
                result = {"protocolVersion": version, "capabilities": {"tools": {"listChanged": False}},
                          "serverInfo": {"name": "pitborn-game-graph", "version": str(GENERATOR_VERSION)},
                          "instructions": INSTRUCTIONS}
            elif method == "ping":
                result = {}
            elif method == "tools/list":
                result = {"tools": TOOLS}
            elif method == "tools/call":
                p = msg.get("params") or {}
                try:
                    data = self.call(p.get("name", ""), p.get("arguments") or {})
                    result = {"content": [{"type": "text", "text": json.dumps(data, indent=1, default=str)}],
                              "isError": bool(isinstance(data, dict) and data.get("error"))}
                except (WriteRefused, KeyError, ValueError, RuntimeError) as e:
                    result = {"content": [{"type": "text", "text": f"{type(e).__name__}: {e}"}], "isError": True}
            elif method in ("resources/list", "prompts/list"):
                result = {method.split("/")[0]: []}
            else:
                return {"jsonrpc": "2.0", "id": mid, "error": {"code": -32601, "message": f"unknown method {method}"}}
            return {"jsonrpc": "2.0", "id": mid, "result": result}
        except Exception as e:  # keep serving after an unexpected failure
            traceback.print_exc(file=sys.stderr)
            return {"jsonrpc": "2.0", "id": mid, "error": {"code": -32603, "message": str(e)}}


def serve(root: Path, db_dir: Path | None = None) -> None:
    server = Server(root, db_dir)
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            reply = {"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "parse error"}}
        else:
            reply = server.handle(msg)
        if reply is not None:
            sys.stdout.write(json.dumps(reply) + "\n")
            sys.stdout.flush()
