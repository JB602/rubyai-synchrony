# Architecture

## Runtime flow

1. `main::main` sets up the native viewport, creates the window icon, and
   starts eframe with Glow. The initial viewport is 1440×900 points with a
   920×600 minimum.
2. `RubyApp::new` loads settings, chooses a root, and calls `from_root`. The
   startup path seeds missing example files before indexing the vault. The
   in-app vault switch instead calls `Vault::open`.
3. `RubyApp::draw` applies theme styling, handles shortcuts and maintenance,
   renders the top/bottom bars and sidebars, then the central workspace and
   overlays. eframe calls it through `App::ui`.
4. Clicks and shortcuts mutate `RubyApp` or dispatch a `Command`. File actions
   use `Dialog` and `apply_dialog`. Reading and presentation return
   `MarkdownAction` values for the app to dispatch.

## Where state lives

| State | Owner | Lifetime |
| --- | --- | --- |
| Note files and folders | Filesystem under the selected vault | Persistent |
| `Vault` note map, folder list, and metadata | `vault.rs` | Rebuilt from disk, with per-note updates on save |
| Open tabs, selected note, editor buffers, history, views, graph position | `RubyApp` and `GraphState` | In memory |
| Theme, sidebar visibility, autosave, line numbers, document widths and alignment, last vault, bookmarks | `Settings` | JSON config |
| Trash and recovery snapshots | Vault's `.ruby/` directory | Persistent side files |
| Loaded image textures | egui context, keyed by path and mtime | In memory |

`Tab::buffer` is the editor's current text. `Tab::saved` is the last saved text
known to the tab. The reader and current outline/properties parse the buffer.
Search, graph, and link lists use the vault index, so a dirty tab's links can
lag behind what the reader shows.

`background_tasks` uses egui's frame clock. It requests a repaint after 700 ms,
checks for a full reindex after 2.5 seconds, and checks autosave after 1.4
seconds when enabled. These are scheduling thresholds, and the work executes
on the UI thread. `save_tab` updates the saved copy only after a successful
disk write. `save_all` attempts every dirty tab and returns the first failure.
Closing a tab, switching vaults, or closing the window stops if a required
save fails. `App::logic` handles the window close request, and `on_exit`
attempts a final save and writes settings.

On Linux, [tray.rs](../src/tray.rs) registers a StatusNotifierItem after a
successful close preflight when the setting is enabled. The window can then
close while the same `RubyApp` state stays in memory. The tray waits for Open
or Quit. Open builds a fresh eframe window with the same tabs and settings.

`app` coordinates the layers. `vault` reads Markdown metadata from
`markdown`. `widgets` uses `GraphData` and `theme::Palette` to paint controls
and the graph. `theme` has no knowledge of a vault or note.
## Agent boundary

`agent.rs` is a versioned JSON CLI over the vault index and a local
proposal queue. It performs no inference or network I/O. Every command
names a vault. Only the GUI applies proposals, after checking the note's
revision and open buffer. `review.rs` renders the review and returns an
action; it does not write files.
