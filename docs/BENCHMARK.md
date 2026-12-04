# Desktop benchmarks

## Large vault

December 4, 2026. Intel i5-11400F, NVIDIA RTX 3060 Ti (615.78.08), KDE Wayland.
The two apps opened byte-identical copies of a synthetic Linux tmpfs vault:
25,000 Markdown notes, 100,000 wiki links, and 52.8 MiB of Markdown.
Each process used a clean profile and opened `Welcome.md` in source mode.
RubyAI was a release build; Obsidian 1.15.1 was run from the official AppImage
after extraction. Its Vulkan warning did not prevent GPU memory reporting.

USS is private RAM summed over the app's process tree. CPU is process CPU time
as a share of one core. GPU memory is driver-reported VRAM, not GPU load.
The harness takes 20 one-second CPU/RAM samples and five VRAM readings.
RubyAI settles for 35 seconds; Obsidian starts sampling at least 20 seconds
after all 25,000 metadata entries are ready. This is an idle benchmark, not
a measure of launch, search, or editing speed.

| Idle metric | RubyAI Synchrony | Obsidian 1.15.1 |
| --- | ---: | ---: |
| Private RAM | 201.383 MiB | 626.437 MiB |
| CPU, one-core scale | 0.000% sampled | 0.749% |
| GPU memory | 20 MiB | 43 MiB |

RubyAI used 68% less private RAM and 53% less GPU memory. Its CPU time was
below this sample's resolution. These are results from one matched round,
not universal rankings. A separate Obsidian run measured 628.052 MiB,
0.600% CPU, and 43 MiB GPU memory. RubyAI and Obsidian began the matched
sample at 35.0 and 106.8 seconds, respectively.

A shorter exploratory run of the previous RubyAI build averaged 27.6% CPU.
It used a 10-second sample and added three starter files, so that result
is diagnostic and not part of the matched table.

Separately, a 25,600-note CLI test verified list pagination, tags, search,
links, and review-only proposals. A headless graph test used 25,000 nodes and
101,000 links to check that the rendered subset stays bounded and keeps the
selected note and its nearest links.

A separate stress fixture reached 100,000 notes, 1.2 million links, and
402.9 MiB of Markdown. Its CLI listing was stopped after five minutes without
returning. Search and context were not tested at that scale.

### Reproduce

Use a disposable fixture. The desktop harness requires Linux, Python with
`psutil`, Node with WebSocket support, KDE Wayland for matching display
conditions, and `nvidia-smi` for GPU data.

```sh
python3 scripts/benchmark_vault.py /tmp/ruby-bench-vault
cargo build --locked --release
dbus-run-session -- python3 scripts/benchmark_desktop.py /tmp/ruby-bench-vault \
  --ruby target/release/ruby-vault --obsidian /path/to/squashfs-root/AppRun \
  --warmup 35 --seconds 20
python3 scripts/smoke_large_vault.py
```

## Small-vault baseline

Measured December 4, 2026 on one Linux x86-64 desktop with KDE Wayland and
an NVIDIA RTX 3060 Ti. Both apps opened the same small disposable vault and
Markdown note. RubyAI Synchrony was a release build; Obsidian was the official
1.15.1 AppImage. Ten one-second samples followed a 12-second warm-up.

| Average | RubyAI | Obsidian |
| --- | ---: | ---: |
| Private RAM (USS), all processes | 34 MiB | 290 MiB |
| CPU, one-core scale | 0.1% | 0.0% |
| GPU memory, all processes | 20 MiB | 31 MiB |

USS excludes memory shared with other processes. GPU memory is driver-reported
per-process memory, not GPU utilization. Obsidian logged a Wayland/Vulkan
compatibility warning, so the GPU figures are not a general comparison.
The apps had different interfaces and features enabled. This test did not
measure startup, typing, large vaults, power, or responsiveness. Results
depend on hardware, configuration, software versions, and workload.
Obsidian used Wayland with the Vulkan disable flag. Ruby also generated its
default sample notes in the disposable vault before Obsidian opened it.
