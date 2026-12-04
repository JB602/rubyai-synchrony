# RubyAI Synchrony

**Local Markdown for people and AI agents.**

Write in a native desktop app. Give agents focused context through a JSON CLI. Review their proposals before applying them.

**[Explore the website](https://theabsoluteinterface.github.io/rubyai-synchrony/)**

[Agent guide](docs/AGENTS_API.md) · [Donate](https://github.com/sponsors/TheAbsoluteInterface)

## A lighter footprint

**34 MiB vs 290 MiB private RAM**, about **88% less** than Obsidian 1.15.1 in
one idle Linux small-vault test. CPU was near idle for both.
[Test conditions and limitations](docs/BENCHMARK.md).

![RubyAI Synchrony reading a Markdown note](site/media/workspace.webp)

## Start

Install a Rust toolchain with edition 2024 support, then:

```sh
git clone https://github.com/TheAbsoluteInterface/rubyai-synchrony.git
cd rubyai-synchrony
cargo run --release
```

Choose a vault from the title bar. Notes remain Markdown files in your folder.

## Work with agents

```sh
./target/release/ruby-vault agent --vault "/path/to/vault" list
./target/release/ruby-vault agent --vault "/path/to/vault" context "Notes/Plan.md"
```

Agents can submit drafts to the local inbox. Open **Review proposals** in the app to compare, apply, or reject them. A changed note or unsaved buffer blocks Apply. No AI provider is required.

![Proposal inbox showing a comparison and review controls](site/media/review.webp)

See the [agent guide](docs/AGENTS_API.md) for revisions, draft submission, and privacy details.

## Explore

Editing · split preview · search · links and backlinks · graph · tags · daily notes · templates · presentations

[Known gaps](docs/KNOWN_GAPS.md) · [Development](docs/DEVELOPMENT.md) · [License: MIT](LICENSE)
