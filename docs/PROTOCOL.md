# Match protocol

**Status: implemented by the server; no browser client yet.** This follows
[ADR 0044](decisions/0044-authoritative-match-server.md). The
`arena-protocol` crate (`crates/arena-protocol`) is the source of truth for
message layouts, limits and decoding, and its tests pin golden frames.
`arena-world` (`crates/arena-world`) implements the transport, tickets,
limits and match lifecycle below. The browser network mode is not written
yet.

This page is an index: a message or route is described in its topic's file ([ADR 0212](decisions/0212-documents-by-topic.md)).

| About | File |
| --- | --- |
| Principles, transport, time, limits | [protocol/transport.md](protocol/transport.md) |
| Messages in both directions, cooldown lists, snapshots | [protocol/messages.md](protocol/messages.md) |
| Combat events | [protocol/events.md](protocol/events.md) |
| `PROTOCOL_VERSION` and `RULES_VERSION`, what each number changed (a line a version, newest first) | [protocol/versions.md](protocol/versions.md) |
| Join tickets, queues and parties, match lifecycle | [protocol/tickets-and-queues.md](protocol/tickets-and-queues.md) |
| Accounts, admin tools, friends | [protocol/accounts.md](protocol/accounts.md) |
| Chat | [protocol/chat.md](protocol/chat.md) |
| Hub worlds | [protocol/hub.md](protocol/hub.md) |
| News, browser telemetry | [protocol/news-and-telemetry.md](protocol/news-and-telemetry.md) |
