"""Pitborn game knowledge graph (ADR 0131).

Built from the repository's own files, never edited by hand:

- `model`: the in-memory graph (nodes, edges) and its id scheme;
- `parse`: the parsers, Python standard library only, so they test anywhere;
- `sources`: which files feed the graph and their fingerprints;
- `guard`: the read-only check for Cypher queries, standard library only;
- `store`: writes the graph to LadybugDB, rebuilds it when a source
  changes, and answers queries (needs the `ladybug` package);
- `mcp_server`: the stdio MCP server; `cli`: `scripts/kg`.
"""

GENERATOR_VERSION = 1
