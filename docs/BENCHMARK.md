# Idle comparison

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
