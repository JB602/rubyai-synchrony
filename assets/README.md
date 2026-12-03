# Design and assets

RubyAI Synchrony pairs a quiet writing surface with an angular workbench. The
pixel mark and ruby selection ink carry the brand; teal marks references and
connections.
The reader uses serif headings while the source view uses an even monospace
baseline and line numbers aligned to the editor's actual wrapping. The
faceted empty-workspace print is separate from the unobstructed title bar.

| Location | Purpose |
| --- | --- |
| [ruby-pixel.png](ruby-pixel.png) | Original 8 × 8 pixel product mark, embedded in the app |
| [ruby.png](ruby.png) | 128 × 128 pixel-sharp export for the README and KDE launcher |
| [ruby.svg](ruby.svg) | Previous faceted R artwork |
| [main.rs](../src/main.rs), `ruby_icon` | Native window icon scaled from the original PNG |
| [theme.rs](../src/theme.rs), `gemstone` | Original PNG rendered in the title bar and settings with nearest-neighbor filtering |
| [theme.rs](../src/theme.rs), `paint_chrome_dither` | Subtle repeated dither used by the title bar and tab chrome |
| [theme.rs](../src/theme.rs), `paint_cut_panel`, `paint_stipple`, `paint_ascii_texture` | Shared native artwork primitives |
| [VeraSeBd.ttf](VeraSeBd.ttf) | Unmodified Bitstream Vera Serif Bold for reading headings, with [license](BITSTREAM_VERA_LICENSE.txt) |
| [app.rs](../src/app.rs), `paint_ruby_print` | Empty workspace artwork |
| [workspace.rs](../src/workspace.rs), [source.rs](../src/source.rs) | Native tab strip, activity rail, command rows, and editor gutter |
| [widgets.rs](../src/widgets.rs), `paint_icon`, `paint_control`, `GraphState::show` | Control geometry, interaction chrome, and the graph |

When replacing the original PNG, regenerate the launcher export from the
project root with `magick assets/ruby-pixel.png -scale 128x128 PNG32:assets/ruby.png`
and rebuild. The KDE launcher keeps the stable `ruby-vault.desktop` filename so
Plasma can associate it with the running window.

The line icons are based on Lucide geometry. Keep the attribution in
[THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md). Graph visuals use the
existing `GraphData` model. Maintain selection, pan, zoom, and the double-click
target when changing how nodes are drawn or arranged.
