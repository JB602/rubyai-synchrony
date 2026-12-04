# RubyAI Synchrony

AI-first local Markdown for agents and humans.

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

## Flow

Inspect the vault through the JSON CLI. Propose a candidate edit. Review the intent. A human applies what belongs in the source files.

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
