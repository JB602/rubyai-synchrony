# RubyAI Synchrony

**Local Markdown for people and AI agents.**

Write in a native desktop app. Give agents focused context through a JSON CLI. Review their proposals before applying them.

**[Explore the website](https://theabsoluteinterface.github.io/rubyai-synchrony/)**

[Agent guide](docs/AGENTS_API.md) · [Donate](https://github.com/sponsors/TheAbsoluteInterface)

## 25,000-note benchmark

**68% less private RAM** than Obsidian 1.15.1 in one idle Linux run. Both apps
opened identical copies of a vault with 25,000 notes and 100,000 links.

| Idle metric | RubyAI | Obsidian |
| --- | ---: | ---: |
| Private RAM | 201 MiB | 626 MiB |
| CPU (one core) | 0.00% sampled | 0.75% |
| GPU memory | 20 MiB | 43 MiB |

[Test conditions and reproduction](docs/BENCHMARK.md).

![RubyAI Synchrony reading a Markdown note](site/media/workspace.webp)

## Start

**[Install with an agent](https://theabsoluteinterface.github.io/rubyai-synchrony/#install)** · [Plain-text setup prompt](site/install-prompt.txt)

### Install a published release

Download the latest Linux or Windows archive from the [GitHub Releases page](https://github.com/TheAbsoluteInterface/rubyai-synchrony/releases).
Release archives contain the ready-to-run executable; no Rust toolchain is
needed. macOS users should build locally as described below.

On Linux:

```sh
tar -xzf rubyai-synchrony-linux-x86_64.tar.gz
cd rubyai-synchrony-linux-x86_64
./ruby-vault --version
./ruby-vault agent schema
./ruby-vault setup --vault "/path/to/vault" --check
```

On Windows PowerShell:

```powershell
Expand-Archive .\rubyai-synchrony-windows-x86_64.zip .\rubyai-synchrony-windows-x86_64
Set-Location .\rubyai-synchrony-windows-x86_64
.\ruby-vault.exe --version
.\ruby-vault.exe agent schema
.\ruby-vault.exe setup --vault "C:\path\to\vault" --check
```

The `--check` form previews the configuration without writing settings or
reading note bodies. Replace it with `setup --vault PATH` only when ready to
record the vault.

For manual setup, install Git, stable Rust, and the [platform prerequisites](docs/INSTALL.md).

```sh
git clone https://github.com/TheAbsoluteInterface/rubyai-synchrony.git
cd rubyai-synchrony
cargo build --release --locked
```

Official release binaries currently target Linux x64 and Windows x64. macOS
developers on Intel or Apple Silicon can clone the repository and build RubyAI
Synchrony locally with the native stable Rust toolchain; published releases do
not currently include macOS binaries.

Launch `./target/release/ruby-vault` on Linux or macOS, or
`.\target\release\ruby-vault.exe` in PowerShell. Choose a vault from the title
bar, or [configure it without opening the app](docs/INSTALL.md#configure-without-launching).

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
