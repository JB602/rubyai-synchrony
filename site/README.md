# RubyAI Synchrony

A native desktop Markdown workspace with a versioned JSON CLI.

[Open the showcase](https://theabsoluteinterface.github.io/rubyai-synchrony/)
[View the repository](https://github.com/TheAbsoluteInterface/rubyai-synchrony)
[Support status](https://theabsoluteinterface.github.io/rubyai-synchrony/support.html)

## Product

RubyAI Synchrony is an open-source MIT desktop Rust GUI for local Markdown.

- Notes stay as plain Markdown in a folder you own.
- [JSON CLI](https://github.com/TheAbsoluteInterface/rubyai-synchrony/blob/main/docs/AGENTS_API.md): `list`, `show`, `search`, `context`, `propose`.
- AI workflows can propose changes for review.
- A human applies the final change.
- No AI provider is required.
- No telemetry.
- Free to modify under the MIT license.

## Agent interface

Run `ruby-vault agent schema` to inspect capabilities. Vault operations
require `--vault PATH`. Read commands return `data` with `api_version: 1`.
Failures return an `error` string on stderr and a nonzero exit status.

- `list [OFFSET]`: up to 100 note summaries; continue with `data.next_offset`.
- `search QUERY`: matching paths, snippets, line numbers, and scores.
- `show PATH`: Markdown and revision for one note.
- `context PATH`: one note under `data.note`, link totals, and up to 20
  linked summaries per direction.
- `propose PATH REVISION REASON`: queues a full Markdown draft from stdin,
  up to 256 KiB. Use `new` for a new note in an existing folder.

The desktop inbox applies or rejects proposals. Changed source notes and
unsaved editor buffers block Apply. Pending drafts are stored under
`.ruby/inbox/`, which can contain sensitive content.

## 25,000-note benchmark

One idle Linux run against Obsidian 1.15.1: 201 vs 626 MiB private RAM (68%
less), 0.00% sampled vs 0.75% CPU, and 20 vs 43 MiB GPU memory. The test vault
contained 25,000 Markdown notes and 100,000 wiki links.
[Test details](https://github.com/TheAbsoluteInterface/rubyai-synchrony/blob/main/docs/BENCHMARK.md).

## Support

Support the project through [GitHub Sponsors](https://github.com/sponsors/TheAbsoluteInterface).

## Direct links

- Showcase: `https://theabsoluteinterface.github.io/rubyai-synchrony/`
- Repository: `https://github.com/TheAbsoluteInterface/rubyai-synchrony`
- Support status: `https://theabsoluteinterface.github.io/rubyai-synchrony/support.html`
