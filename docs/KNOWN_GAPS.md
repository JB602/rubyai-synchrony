# Known gaps and follow-up priorities

These findings come from the current source. Use the indicated functions when
rechecking them, since the line numbers and behavior may change.

| Priority | Current behavior | Useful next check |
| --- | --- | --- |
| Data safety | `save_recovery` writes dirty buffers after successful manual saves and as a fallback if final shutdown saves fail. It requires dirty buffers to remain. No startup reader restores the snapshot. | Persist recovery during editing and test restoring after an interrupted session. Document how stale snapshots are retired. |
| Data safety | Reload can replace a dirty buffer with the indexed version. Moving notes to trash drops the affected tabs, including dirty buffers. Saves do not detect edits made by another process since the tab opened. | Define what users should keep in each conflict. Test reload and trash with dirty tabs, and save after an external edit. |
| Storage boundary | `normalize_key` is lexical and `Vault::abs` joins paths without verifying that the destination stays under the vault. Image loading has a separate direct join. | Decide the containment and symlink policy, then validate it before writes, moves, and attachment reads. |
| Startup | `from_root` calls `create_starter_vault` for the resolved root on startup, including a saved vault. It creates standard folders and writes missing sample notes. | Seed only when intentionally starting a new sample vault and test reopening a pre-existing vault. |
| Rename and trash | Rename currently rewrites wiki-link prefixes by text replacement. It can match similarly named targets, misses Markdown links, and folder moves do not rewrite links. Move and rewrite are separate writes. Trash names use epoch seconds and a basename. | Exercise aliases, fragments, repeated names, folder moves, open dirty tabs, interrupted writes, and unique trash destinations. |
| Persistence | Bookmarks are a flat vector of relative paths shared across vaults. Tabs, tab pins, history, and view mode live in memory. | Clarify vault-scoped state and migration expectations before adding persistence. |
| Navigation | Source and split views reveal the search hit's source line. The inspector outline is display-only, and wiki-link navigation ignores heading fragments. | Add heading navigation and check that reveal behaves consistently between source and reading views. |
| Markdown parsing | The custom parser covers a subset of Markdown and common extensions such as wiki links and callouts. Properties are flat key/value strings, tasks in reading view are display-only, and slide splitting scans horizontal delimiter lines. | Use fixture vaults with nested YAML, nested inline emphasis, task edits, links, and fenced slide delimiters when extending support. |
| Scale | Refresh reads all notes periodically but reuses parsed metadata for unchanged content. The current buffer may be parsed more than once per frame. Backlinks and mentions scan the index, and the graph rebuilds node and edge data on demand. | Profile a realistic large vault before choosing further caches or incremental indexing. |

Hosted accounts, cloud sync, publishing, and a plugin marketplace are outside
Ruby's local-first scope.
