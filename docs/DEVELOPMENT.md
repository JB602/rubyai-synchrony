# Development and verification

Run commands from the project directory. The manifest uses Rust 2024,
`eframe` 0.38 with Glow, Wayland and X11, `image` with PNG/JPEG only,
`serde`/`serde_json`, `walkdir`, `notify` for desktop file watching, and
native platform directories, URL handling, and local dates.
Use the dependency versions recorded in `Cargo.lock` when building.

```bash
cargo fmt --all -- --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --release --offline
```

`--offline` assumes dependencies are cached locally. On a fresh machine,
first run `cargo fetch --locked`. The built executable is
`target/release/ruby-vault`. Rebuilding that executable refreshes the
app launched from the project.

## Isolated GUI check

The normal launch picks the last vault saved in settings before consulting
`RUBY_VAULT`. Isolate both variables to test with the generated starter notes.

```bash
ruby_demo_dir="$(mktemp -d)"
RUBY_VAULT="$ruby_demo_dir/vault" XDG_CONFIG_HOME="$ruby_demo_dir/config" \
  ./target/release/ruby-vault
```

The temporary vault and settings remain under `$ruby_demo_dir` for
inspection. Manually check all three themes, a narrow window,
long tab titles, editor and reading layouts, the graph, and any changed modal.
Use a disposable vault for rename, delete, save-failure, or recovery checks.
Use egui headless events for automated shortcuts. Injecting keys into the live
desktop can prompt for input permission and deliver them to another window.

In the source editor, choose **Add link** and type in the target field. Use
Up/Down to highlight a note and Enter to fill in its path. Choose **Link to
note** to insert a whole-note link, or select a heading or paragraph. Type
`#` after the note path to filter headings and paragraphs in the same field.

The [installation guide](INSTALL.md) covers native toolchains and the
headless setup command. Desktop CI builds and runs the tests on Linux and
Windows x64. macOS Intel and Apple Silicon remain locally buildable with the
native stable Rust toolchain, but automated releases do not include macOS
binaries. The tests do not exercise a physical window manager on those
runners.

The manually triggered or version-tagged `.github/workflows/tagged-build.yml`
workflow packages and uploads one artifact per successful native platform. A
runner failure on one platform does not remove artifacts produced by the
other platforms. A version tag is checked against `Cargo.toml`, but creating a
GitHub release and attaching the downloaded archives remains a manual step.

## Existing tests

- `vault::tests` covers link resolution/backlinks, unique notes and search,
  and a basic wiki-link rewrite after rename.
- `markdown::tests` covers frontmatter, blocks/tasks, slides, and inline
  links/tags/delimiters.
- `app::tests::renders_all_primary_workspaces_headlessly` runs the real draw
  function over a temporary vault. It exercises source, reading, compact
  light split, graph, command palette, settings, and presentation. The test
  asserts draw output and selected shortcut outcomes. Visual geometry,
  accessibility, and interaction regressions still benefit from manual review.
- `app::tests::failed_save_preserves_edits_when_closing_or_switching_vaults`
  forces a write failure in a temporary vault. It covers retaining edits,
  saving unaffected tabs, and canceling a close request until retry succeeds.

For a narrow patch, run the affected module's tests first, such as
`cargo test --locked --offline vault::tests`. For changes across app state,
rendering, or persistence, run the full checks above.
