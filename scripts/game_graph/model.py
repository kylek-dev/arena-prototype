"""The in-memory game graph: typed nodes and edges, each traceable to a source file.

Node ids are `<kind>:<key>` in lower case (`class:sunwarden`,
`ability:sunwarden/anvil_blow`, `icon:anvil-blow`, `adr:0122`,
`file:assets/data/visuals.toml`), so a node can be named without a search.
Every node records the file it came from (`source`, repository-relative) and,
where practical, the 1-based `line`; every edge may carry the same.
"""
from __future__ import annotations

from dataclasses import dataclass, field


@dataclass
class Node:
    id: str
    label: str
    name: str
    source: str
    line: int | None = None
    props: dict = field(default_factory=dict)
    # False for a node only known from a reference (an icon id no file has).
    placeholder: bool = False


@dataclass
class Edge:
    type: str
    src: str
    dst: str
    props: dict = field(default_factory=dict)


class Graph:
    def __init__(self) -> None:
        self.nodes: dict[str, Node] = {}
        self.edges: list[Edge] = []
        self._edge_keys: dict[tuple, Edge] = {}

    def add(self, label: str, id: str, name: str, source: str, line: int | None = None, **props) -> Node:
        """Add a node, or fill in one first created as a placeholder."""
        node = self.nodes.get(id)
        clean = {k: v for k, v in props.items() if v is not None}
        if node is None:
            node = Node(id, label, name, source, line, clean)
            self.nodes[id] = node
        elif node.placeholder:
            node.label, node.name, node.source, node.line = label, name, source, line
            node.props.update(clean)
            node.placeholder = False
        else:
            for k, v in clean.items():
                node.props.setdefault(k, v)
        return node

    def ensure(self, label: str, id: str, name: str, source: str, line: int | None = None, **props) -> Node:
        """A node referenced before (or without) its definition: created as a placeholder."""
        node = self.nodes.get(id)
        if node is None:
            node = Node(id, label, name, source, line, {k: v for k, v in props.items() if v is not None}, True)
            self.nodes[id] = node
        return node

    def link(self, type: str, src: str, dst: str, **props) -> Edge | None:
        """Add an edge once per (type, src, dst); a repeat counts in `count`."""
        if src == dst or src not in self.nodes or dst not in self.nodes:
            return None
        key = (type, src, dst)
        edge = self._edge_keys.get(key)
        if edge is not None:
            edge.props["count"] = edge.props.get("count", 1) + 1
            return edge
        edge = Edge(type, src, dst, {k: v for k, v in props.items() if v is not None})
        self.edges.append(edge)
        self._edge_keys[key] = edge
        return edge

    def by_label(self, label: str) -> list[Node]:
        return [n for n in self.nodes.values() if n.label == label]

    def counts(self) -> tuple[dict[str, int], dict[str, int]]:
        nodes: dict[str, int] = {}
        for n in self.nodes.values():
            nodes[n.label] = nodes.get(n.label, 0) + 1
        edges: dict[str, int] = {}
        for e in self.edges:
            edges[e.type] = edges.get(e.type, 0) + 1
        return dict(sorted(nodes.items())), dict(sorted(edges.items()))

    def to_json(self) -> dict:
        """Plain data for the dashboard and for tests."""
        return {
            "nodes": [
                {"id": n.id, "label": n.label, "name": n.name, "source": n.source, "line": n.line,
                 "placeholder": n.placeholder, "props": n.props}
                for n in self.nodes.values()
            ],
            "edges": [{"type": e.type, "src": e.src, "dst": e.dst, "props": e.props} for e in self.edges],
        }
