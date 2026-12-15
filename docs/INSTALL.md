# Installation

## With an agent

Give a terminal-capable agent the [setup prompt](../site/install-prompt.txt).
It asks the agent to identify your platform, build the official source, and
confirm the vault and settings paths before writing anything. A plain-text
copy is also on the [official site](https://theabsoluteinterface.github.io/rubyai-synchrony/#install).

## Download a published release

Official release archives are available from the [GitHub Releases page](https://github.com/TheAbsoluteInterface/rubyai-synchrony/releases).
They currently include Linux x64 and Windows x64 binaries. macOS Intel and
Apple Silicon users can build locally using the instructions below; macOS
binaries are not included in automated releases.

On Linux, download `rubyai-synchrony-linux-x86_64.tar.gz`, then run:

```sh
tar -xzf rubyai-synchrony-linux-x86_64.tar.gz
cd rubyai-synchrony-linux-x86_64
./ruby-vault --version
./ruby-vault agent schema
./ruby-vault setup --vault "/path/to/vault" --check
```

On Windows PowerShell, download `rubyai-synchrony-windows-x86_64.zip`, then run:

```powershell
Expand-Archive .\rubyai-synchrony-windows-x86_64.zip .\rubyai-synchrony-windows-x86_64
Set-Location .\rubyai-synchrony-windows-x86_64
.\ruby-vault.exe --version
.\ruby-vault.exe agent schema
.\ruby-vault.exe setup --vault "C:\path\to\vault" --check
```

The `--check` form previews the configuration without writing settings or
reading note bodies. Replace it with `setup --vault PATH` only when ready to
record the vault. The release archives do not install a system package, add a
launcher, or modify `PATH`.

## Manual build

Install Git and a current stable [Rust toolchain](https://rustup.rs/).

| Platform | Additional prerequisites |
| --- | --- |
| Linux | A desktop session with OpenGL, Wayland or X11, and the system development libraries. Debian/Ubuntu examples: `build-essential`, `pkg-config`, `libgl1-mesa-dev`, `libwayland-dev`, `libxkbcommon-dev`. |
| macOS (Apple Silicon or Intel) | [Xcode Command Line Tools](https://developer.apple.com/documentation/xcode/installing-the-command-line-tools) (`xcode-select --install`). Use the native Rust toolchain for the Mac. macOS binaries are not included in automated releases. |
| Windows (x64) | [MSVC C++ build tools and the Windows SDK](https://rust-lang.github.io/rustup/installation/windows-msvc.html). Use Rust's MSVC toolchain. |

Build on the target computer:

```sh
git clone https://github.com/TheAbsoluteInterface/rubyai-synchrony.git
cd rubyai-synchrony
cargo build --release --locked
```

Run `./target/release/ruby-vault` on Linux or macOS, or
`.\target\release\ruby-vault.exe` in PowerShell. Use the vault control in the
title bar to select a folder. The source build does not install a system
package, add a launcher, or modify `PATH`.

## Configure without launching

Close the running desktop app first so it cannot overwrite the new setting
on exit. Replace `/path/to/vault` with an existing folder. On Windows, use the
PowerShell executable path above and a Windows folder path.

```sh
./target/release/ruby-vault --version
./target/release/ruby-vault agent schema
./target/release/ruby-vault setup --vault "/path/to/vault" --check
./target/release/ruby-vault setup --vault "/path/to/vault"
```

The preview writes nothing. Both forms return versioned JSON with the
canonical vault, settings file, previous vault, and whether settings would
change or were written. Applying updates only `last_vault`, preserving other
settings. Neither form reads note bodies, initializes the vault, or launches
the app. Launching the desktop app can seed starter notes in an empty vault.

Settings locations (unless overridden):

| Platform | Settings file |
| --- | --- |
| Linux | `~/.config/ruby-vault/settings.json` |
| macOS | `~/Library/Application Support/ruby-vault/settings.json` |
| Windows | `%APPDATA%\ruby-vault\settings.json` |

`RUBY_CONFIG_HOME` sets the application settings directory directly.
`XDG_CONFIG_HOME` still works as a base directory with the `ruby-vault`
subdirectory. To keep using a previous macOS installation's settings under
`~/.config/ruby-vault`, set `RUBY_CONFIG_HOME` to that directory.
