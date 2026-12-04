# Vault and Markdown

## Files and indexing

The runtime chooses `Settings::last_vault`, then `RUBY_VAULT`, then
`~/Documents/Ruby Vault`. Settings live at
`$XDG_CONFIG_HOME/ruby-vault/settings.json` when that variable is set,
or `~/.config/ruby-vault/settings.json` otherwise.

`Vault::refresh` walks the root, skips dot entries, `node_modules`, and
`target`, and reads UTF-8 `.md` and `.markdown` files. Entries use
vault-relative strings with slash separators. Unchanged content reuses parsed
metadata; changed content is parsed again. Creation normally appends
`.md` and finds a numbered free name. `save_note` writes to a sibling
temporary file and renames it into place, then updates its in-memory note.
Deleting moves a file or folder under `.ruby/trash/`.

`Note::from_source` stores content, timestamps, and parsed metadata. The
index title is the first level-one heading or file stem. Tabs use the filename
stem, so their labels can differ from search and graph labels.

## Links and queries

`Vault::resolve` tries root-relative paths, source-folder paths, and then
case-insensitive title or stem matches. It strips a heading fragment and
decodes encoded spaces. Ambiguous names can choose the first matching note
in index order. Backlinks also compare title and stem text, so their match
criteria are broader than graph edges.

`search` weights title and path matches above per-line substring matches,
sorts by score, and caps the result list at 250. A line number of zero
indicates a title/path hit. `Vault::graph` emits a stable note list and
directed edge pairs indexed into that list. Local graph expansion traverses
incoming and outgoing links. The full view currently requests depth two
for a local graph.

## Parsing and rendering

`Document::parse` builds blocks, headings, links, tags, and embeds. It
recognizes headings, quotes, callouts, task and ordinary list items, fences,
tables, dividers, and images. Inline parsing handles links and common
formatting. `parse_properties` scans the opening frontmatter separately.

`markdown::render` paints blocks directly in egui. It returns note and URL
actions for callers to dispatch. Standalone image blocks load local PNG/JPEG
files and cache textures by path and modification time. Presentation uses
`slides` to split the note after frontmatter removal and renders each
result through the same Markdown renderer.

When changing Markdown syntax, check both the metadata that the vault reads
and the actions the renderer emits. When changing paths or writes, check the
known storage and data safety issues in [Known gaps](../docs/KNOWN_GAPS.md)
before testing on real notes.
