"""The read-only check for Cypher handed to `kg_query` (standard library only).

Two layers keep the graph read-only: the database is opened in LadybugDB's
read-only mode, which refuses writes itself, and this check refuses a query
before it runs if, outside string literals and comments, it uses a clause that
writes, changes the schema, touches files or extensions, or runs a procedure
other than the read-only catalogue calls listed here. The graph is a build
product: its facts live in the source files.
"""
from __future__ import annotations

import re

WRITE_WORDS = {
    "CREATE", "MERGE", "SET", "DELETE", "DETACH", "REMOVE", "DROP", "ALTER", "COPY",
    "LOAD", "ATTACH", "DETACH", "INSTALL", "UNINSTALL", "IMPORT", "EXPORT", "CHECKPOINT",
    "BEGIN", "COMMIT", "ROLLBACK", "USE", "TRUNCATE", "RENAME", "INSERT", "UPDATE",
}
# CALL is allowed only for these read-only catalogue functions.
READ_ONLY_CALLS = {"show_tables", "table_info", "show_connection", "db_version", "show_functions",
                   "current_setting", "show_indexes"}


class WriteRefused(ValueError):
    """The query would change the graph or reach outside it."""


def strip_literals(query: str) -> str:
    """The query with string literals, backtick names and comments blanked out."""
    out = []
    i, n = 0, len(query)
    while i < n:
        ch = query[i]
        if ch in "'\"`":
            j = i + 1
            while j < n:
                if query[j] == "\\" and ch != "`":
                    j += 2
                    continue
                if query[j] == ch:
                    if j + 1 < n and query[j + 1] == ch:  # doubled quote escape
                        j += 2
                        continue
                    break
                j += 1
            out.append(" " if ch != "`" else " _name_ ")
            i = j + 1
        elif query.startswith("//", i) or query.startswith("--", i):
            j = query.find("\n", i)
            i = n if j < 0 else j
        elif query.startswith("/*", i):
            j = query.find("*/", i + 2)
            i = n if j < 0 else j + 2
            out.append(" ")
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def check_read_only(query: str) -> None:
    """Raise WriteRefused unless the query only reads the graph."""
    if not query or not query.strip():
        raise WriteRefused("empty query")
    bare = strip_literals(query)
    if ";" in bare.strip().rstrip(";"):
        raise WriteRefused("one statement at a time")
    words = [(m.group(0), m.start()) for m in re.finditer(r"[A-Za-z_][A-Za-z_0-9]*", bare)]
    for i, (w, at) in enumerate(words):
        if bare[:at].rstrip().endswith("."):
            continue  # a property such as `s.use` is not a clause
        up = w.upper()
        if up in WRITE_WORDS:
            raise WriteRefused(f"{up} is not allowed: the game graph is read-only (edit the source files instead)")
        if up == "CALL":
            nxt = words[i + 1][0].lower() if i + 1 < len(words) else ""
            if nxt not in READ_ONLY_CALLS:
                raise WriteRefused(f"CALL {nxt or '?'} is not allowed; read-only calls: {', '.join(sorted(READ_ONLY_CALLS))}")
