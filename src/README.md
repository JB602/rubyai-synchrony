# Source map

Use this page to find the first function to read for a change. The
[architecture guide](../docs/ARCHITECTURE.md) explains how these modules
fit together.

| Task | Start here | Also inspect |
| --- | --- | --- |
| Startup, viewport, icon, renderer | [main.rs](main.rs), `main`, `ruby_icon` | [app.rs](app.rs), `new`, `from_root`, `config_path` |
| Agent tools and proposal review | [agent.rs](agent.rs), [review.rs](review.rs) | [app.rs](app.rs), `complete_review` |
| Add a command or key binding | [app.rs](app.rs), `Command`, `COMMANDS`, `run_command`, `process_shortcuts` | Palette and quick-switcher windows, settings shortcut list, root README |
| Change files, folders, or templates | [app.rs](app.rs), `Dialog`, `apply_dialog`, `open_daily_note` | [vault.rs](vault.rs), public file operations and `ensure_daily_note` |
| Change editor or reader | [source.rs](source.rs), [markdown.rs](markdown.rs), [app.rs](app.rs), `editor` | `Tab`, `save_active`, `close_tab`, `reading_view` |
| Improve navigation or search | [app.rs](app.rs), `open_note`, `navigate_history`, `search_panel`, `right_panel` | [vault.rs](vault.rs), `resolve`, `search`, `backlinks`, `outgoing`, `unlinked_mentions` |
| Change tags, links, or properties | [markdown.rs](markdown.rs), `Document::parse`, `parse_inlines`, `parse_properties` | [vault.rs](vault.rs), `Note::from_source`, `tags` and link resolution |
| Improve graph contents or drawing | [vault.rs](vault.rs), `Vault::graph` | [app.rs](app.rs), `full_graph`, `graph_controls`, and [widgets.rs](widgets.rs), `GraphState::show` |
| Change graphic style or controls | [theme.rs](theme.rs), `Palette` and shared painters | [workspace.rs](workspace.rs), [widgets.rs](widgets.rs), `paint_icon`, `paint_control`, and [app.rs](app.rs), `paint_ruby_print`, `window_frame` |
| Change settings or saving | [app.rs](app.rs), `Settings`, `load_settings`, `save_settings`, `save_all`, `save_recovery` | `background_tasks`, `on_exit` and [vault.rs](vault.rs), `save_note`, `atomic_write` |

The app dispatches note navigation and file writes. Shared widgets return
egui responses and the renderer returns `MarkdownAction`. Keep visual
changes in those layers and keep filesystem rules in the vault.

For format and path rules, read [Vault and Markdown](VAULT_AND_MARKDOWN.md).
For test commands, see [Development](../docs/DEVELOPMENT.md).
