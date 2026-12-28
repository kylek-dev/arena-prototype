# Match protocol

**Status: implemented by the server; no browser client yet.** This follows
[ADR 0044](decisions/0044-authoritative-match-server.md). The
`arena-protocol` crate (`crates/arena-protocol`) is the source of truth for
message layouts, limits and decoding, and its tests pin golden frames.
`arena-world` (`crates/arena-world`) implements the transport, tickets,
limits and match lifecycle below. The browser network mode is not written
yet.
