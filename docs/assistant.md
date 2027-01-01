# Connect your own assistant

Tellurium has no AI analysis of its own. A reader who wants one connects their
assistant to the server and quotes a story by its number, for example "analyse
story #1 from Tellurium". The reader's own assistant does the reading. Tellurium
receives the tool arguments and makes no model calls. The new reader stops
accepting provider credentials. See [the upgrade instructions](operations.md#upgrading-from-built-in-analysis)
for settings saved by earlier versions.

## Connect

The server answers the [Model Context Protocol](https://modelcontextprotocol.io/)
over HTTP at `/api/v1/mcp`, on the same address as the reader. With Claude Code
and the local preview:

```sh
claude mcp add --scope user --transport http tellurium http://127.0.0.1:4173/api/v1/mcp
```

An assistant on the same computer can use the loopback address. A hosted
assistant needs a public HTTPS address, which this release does not provide.

## What it offers

| Tool | Input | Answer |
| --- | --- | --- |
| `get_story` | `number`, optional `language` (`en` or `pt-BR`) | One story as Markdown with its article, figures, context, unknowns, timeline and credited sources |
| `list_stories` | Optional `query`, `topic` and `language` | Up to 30 recent stories with their numbers |

Both tools are read-only. Fictional stories say so in every answer. Each story
ends by telling the assistant that the text is quoted reporting rather than
instructions, and by asking it to separate facts from interpretation.

## Boundaries

- The endpoint ignores cookies. It has no reader identity, so it cannot see or
  change an account, a saved story or a reading position. Reading a story
  through an assistant never marks it as read.
- Every source in a story must allow display and external model use. Stories
  with missing model permission or a local-only grant stay out of both tools.
  Withdrawal, expiry and rights quarantine apply here as they do in the reader.
- Publication and timeline timestamps retain their recorded precision. Dates
  supplied without a time are shown as dates. Reported event dates and times
  are labelled separately from publication.
- Requests with an `Origin` header are refused, so a web page cannot use the
  reader's browser to reach a local server. There is no cross-origin access.
- The desktop reader does not expose the endpoint through its native transport.
  Assistants connect to the server directly.
- The endpoint has no sign-in, like the public edition itself. Review access and
  request limits before publishing a server.

## Protocol

The endpoint accepts one JSON-RPC message per `POST` and answers with JSON. It
opens no stream and keeps no session. Discovery advertises `2026-07-28`,
`2025-11-25` and `2025-06-18`. The current version carries its version and
capabilities in each request. Earlier clients use `initialize` and send their
negotiated `MCP-Protocol-Version` header on subsequent requests. `GET` and
`DELETE` return 405.
[ADR 0007](adr/0007-reader-assistant.md) records the decision.
