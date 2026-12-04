# RubyAI Synchrony

**Local Markdown for people and AI agents.**

Write in a native desktop app. Give agents focused context through a JSON CLI. Review their proposals before applying them.

[Website](https://theabsoluteinterface.github.io/rubyai-synchrony/) · [Agent guide](docs/AGENTS_API.md) · [Donate](https://github.com/sponsors/TheAbsoluteInterface)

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

## Idle memory

In one small-vault Linux test, RubyAI used **35 MiB** of private RAM versus
**287 MiB** for Obsidian 1.15.1, about **88% less**. Idle CPU was near zero
for both. This is one measurement, not a speed or large-vault claim.
[Conditions and limitations](docs/BENCHMARK.md).

[Known gaps](docs/KNOWN_GAPS.md) · [Development](docs/DEVELOPMENT.md) · [License: MIT](LICENSE)
