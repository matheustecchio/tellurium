# Connect your own assistant

Tellurium has no AI analysis of its own. A reader who wants one connects their
assistant to the server and quotes a story by its number, for example "analyse
story #1 from Tellurium". The reader's own assistant does the reading. Tellurium
calls no model, stores no provider key and never learns what was asked.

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
- It serves every story in `visible_stories`. Withdrawn, expired or quarantined
  display permission hides a story here as it does in the reader.
- The `allow_ai` source permission does not restrict it. That permission covers
  model processing by Tellurium. The maintainer decided on 2026-12-31 that text
  a reader can open may also be read by the assistant that reader chose.
- Requests with an `Origin` header are refused, so a web page cannot use the
  reader's browser to reach a local server. There is no cross-origin access.
- The desktop reader does not expose the endpoint through its native transport.
  Assistants connect to the server directly.
- The endpoint has no sign-in, like the public edition itself. Review access and
  request limits before publishing a server.

## Protocol

The endpoint accepts one JSON-RPC message per `POST` and answers with JSON. It
opens no stream and keeps no session. It supports version `2026-07-28`, where
each request carries its version and capabilities, and clients of `2025-11-25`
and `2025-06-18` that start with `initialize`. `GET` and `DELETE` return 405.
[ADR 0007](adr/0007-reader-assistant.md) records the decision.
