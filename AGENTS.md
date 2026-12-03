# Working on Ruby

Ruby is a native Rust desktop Markdown vault. Keep its UI in Rust/egui and
preserve plain Markdown as the source of truth. Keep user vaults and settings
out of development fixtures. Use a temporary vault and config directory for
manual checks.

- Pick a change point in the [source map](src/README.md).
- Read the [storage and Markdown guide](src/VAULT_AND_MARKDOWN.md) before
  changing files, links, indexing, or rendering.
- Follow the [development and verification guide](docs/DEVELOPMENT.md).
- Check [known gaps](docs/KNOWN_GAPS.md) when planning compatibility work.
- See [design and assets](assets/README.md) for visual changes and icon credit.

Use the [agent interface](docs/AGENTS_API.md) for external integrations.
Keep the closest guide current when behavior changes.
