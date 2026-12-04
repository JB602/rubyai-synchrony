# Website presets

| Preset | Page | Style |
| --- | --- | --- |
| experimental | [index.html](index.html) | Default homepage, with the scroll ruler |
| Current | [current.html](current.html) | Archived REX-inspired design |

The preset links switch pages without scripts or saved browser settings. The
exact Current design before the picker was added is tagged `site-current`.
`experimental.html` redirects to the homepage so old links still work.

Both pages share product assets in `media/`. The homepage tracks the current
benchmark in [`docs/BENCHMARK.md`](../docs/BENCHMARK.md); Current shows the
historical small-vault test.
The experimental stylesheet layers over shared styles without changing Current.
Its scroll ruler progressively enhances the native scrollbar on wider screens.
