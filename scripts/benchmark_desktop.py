#!/usr/bin/env python3
"""Measure Linux desktop app resource use in fresh copies of a fixture vault."""

import argparse
import contextlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import statistics
import subprocess
import tempfile
import time

import psutil

MIB = 1024 * 1024


@contextlib.contextmanager
def subprocess_group(command, environment, log_path):
    with log_path.open("wb") as log:
        process = subprocess.Popen(command, env=environment, stdout=log, stderr=log,
                                   start_new_session=True)
        try:
            yield process
        finally:
            with contextlib.suppress(ProcessLookupError):
                os.killpg(process.pid, signal.SIGTERM)
            try:
                process.wait(timeout=4)
            except subprocess.TimeoutExpired:
                with contextlib.suppress(ProcessLookupError):
                    os.killpg(process.pid, signal.SIGKILL)
                process.wait(timeout=4)


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value), encoding="utf-8")


def prepare_obsidian(vault, config):
    write_json(config / "obsidian" / "obsidian.json", {
        "vaults": {"benchmark": {"path": str(vault), "ts": int(time.time() * 1000), "open": True}}
    })
    leaf = {"type": "leaf", "id": "tool", "state": {
        "type": "markdown", "state": {"file": "Welcome.md", "mode": "source", "source": True}
    }}
    explorer = {"type": "leaf", "id": "files", "state": {
        "type": "file-explorer", "state": {"sortOrder": "alphabetical"}
    }}
    write_json(vault / ".obsidian" / "workspace.json", {
        "main": {"id": "main", "type": "split", "direction": "vertical", "children": [
            {"id": "tabs", "type": "tabs", "children": [leaf]}
        ]},
        "left": {"id": "left", "type": "split", "direction": "horizontal", "width": 260,
                 "children": [{"id": "sidebar", "type": "tabs", "children": [explorer]}]},
        "right": {"id": "right", "type": "split", "direction": "horizontal",
                  "width": 260, "collapsed": True, "children": []},
        "active": "tool", "lastOpenFiles": ["Welcome.md"],
    })


def gpu_memory(pids):
    if not shutil.which("nvidia-smi"):
        return None
    result = subprocess.run(["nvidia-smi", "-q", "-d", "PIDS"], text=True,
                            capture_output=True, timeout=6, check=True)
    matches = re.findall(r"Process ID\s*:\s*(\d+)[\s\S]*?Used GPU Memory\s*:\s*(\d+) MiB",
                         result.stdout)
    values = [int(mib) for pid, mib in matches if int(pid) in pids]
    return sum(values) if values else None


def snapshot(root, memory=False):
    cpu = {}
    uss = 0
    for proc in [root, *root.children(recursive=True)]:
        try:
            timing = proc.cpu_times()
            cpu[(proc.pid, proc.create_time())] = timing.user + timing.system
            if memory:
                uss += proc.memory_full_info().uss
        except (psutil.NoSuchProcess, psutil.ZombieProcess):
            continue
    return cpu, uss / MIB


def monitor(process, warmup, seconds, log_path):
    root = psutil.Process(process.pid)
    time.sleep(warmup)
    if process.poll() is not None:
        raise RuntimeError(f"App exited during warm-up. See {log_path}")
    start = previous_at = time.monotonic()
    start_wall = time.time()
    previous, _ = snapshot(root)
    total_cpu = 0.0
    memory, gpu = [], []
    for i in range(seconds):
        time.sleep(max(0, start + i + 1 - time.monotonic()))
        if process.poll() is not None:
            raise RuntimeError(f"App exited during sampling. See {log_path}")
        current, uss = snapshot(root, memory=True)
        previous_at = time.monotonic()
        total_cpu += sum(max(0, value - previous.get(key, value if key[1] < start_wall else 0))
                         for key, value in current.items())
        previous = current
        memory.append(uss)
        if i % 4 == 0:
            value = gpu_memory({pid for pid, _ in current})
            if value is not None:
                gpu.append(value)
    return {
        "cpu_pct_one_core": round(100 * total_cpu / (previous_at - start), 3),
        "uss_mib": round(statistics.mean(memory), 3),
        "vram_mib": round(statistics.mean(gpu), 3) if gpu else None,
    }


def wait_for_obsidian(log_path, note_count):
    match = re.search(r"DevTools listening on ws://127\.0\.0\.1:(\d+)/", log_path.read_text(errors="replace"))
    if not match:
        raise RuntimeError(f"Did not find the local Obsidian status endpoint in {log_path}")
    result = subprocess.run(["node", "-e", """
const args = process.argv.slice(1);
const address = 'http://127.0.0.1:' + args[0];
async function check(tab) {
    const ws = new WebSocket(tab.webSocketDebuggerUrl);
    const value = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => resolve(null), 2500);
      ws.addEventListener('error', reject);
      ws.addEventListener('open', () => ws.send(JSON.stringify({
        id: 1, method: 'Runtime.evaluate', params: { returnByValue: true, expression:
          'globalThis.app && (() => { const f = app.vault.getMarkdownFiles(); return [f.length, app.workspace.getActiveFile()?.path, f.filter(note => app.metadataCache.getFileCache(note)).length]; })()'}
      })));
      ws.addEventListener('message', e => {
        const msg = JSON.parse(e.data);
        if (msg.id === 1) {
          clearTimeout(timer);
          resolve(msg.result?.result?.value);
        }
      });
    }).catch(() => null);
    ws.close();
    return value;
}
(async () => {
  let value;
  const deadline = Date.now() + 5 * 60 * 1000;
  while (Date.now() < deadline) {
    const tabs = await (await fetch(address + '/json/list')).json();
    for (const tab of tabs.filter(t => t.type === 'page')) {
      value = await check(tab) || value;
      if (value?.[0] === Number(args[1]) && value[1] === 'Welcome.md' && value[2] === value[0]) return;
    }
    await new Promise(r => setTimeout(r, 4000));
  }
  console.error('Unexpected Obsidian window state:', value);
  process.exitCode = 1;
})().catch(e => { console.error(e); process.exitCode = 1; });
""", match[1], str(note_count)], timeout=320)
    if result.returncode:
        raise RuntimeError(f"Obsidian did not open Welcome.md in the expected fixture: {log_path}")


def run_app(label, path, source, base, run_dir, options):
    run_dir.mkdir()
    vault = run_dir / "vault"
    shutil.copytree(source, vault, ignore=shutil.ignore_patterns(".*"))
    config = run_dir / "config"
    log = run_dir / "app.log"
    environment = dict(base, XDG_CONFIG_HOME=str(config), XDG_CACHE_HOME=str(run_dir / "cache"),
                       XDG_DATA_HOME=str(run_dir / "data"), RUBY_VAULT=str(vault))
    command = [str(path)]
    if label == "obsidian":
        prepare_obsidian(vault, config)
        command += ["--disable-updates", "--ozone-platform=wayland", "--remote-debugging-address=127.0.0.1",
                    "--remote-debugging-port=0", "--window-size=1440,900"]
        if options.disable_obsidian_vulkan:
            command += ["--disable-vulkan"]
    with subprocess_group(command, environment, log) as process:
        started = time.monotonic()
        warmup = options.warmup
        if label == "obsidian":
            time.sleep(12)
            wait_for_obsidian(log, options.note_count)
            warmup = max(20, warmup - (time.monotonic() - started))
        settle_elapsed = time.monotonic() - started + warmup
        results = monitor(process, warmup, options.seconds, log)
    return dict(app=label, sampled_after_s=round(settle_elapsed, 1), **results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("vault", type=Path)
    parser.add_argument("--ruby", type=Path, required=True)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--obsidian", type=Path, required=True, help="Extracted official AppRun")
    parser.add_argument("--disable-obsidian-vulkan", action="store_true")
    parser.add_argument("--virtual", action="store_true", help="Start private KWin; use with dbus-run-session")
    parser.add_argument("--only", choices=["ruby", "baseline", "obsidian"])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--warmup", type=int, default=30, help="Minimum seconds before sampling (Obsidian also waits for indexing)")
    parser.add_argument("--seconds", type=int, default=20)
    options = parser.parse_args()
    if min(options.runs, options.warmup, options.seconds) < 1:
        parser.error("durations and run count must be positive")
    source = options.vault.resolve(strict=True)
    if not (source / "Welcome.md").is_file():
        parser.error("the disposable fixture must contain Welcome.md")
    if (source / ".obsidian").exists() or (source / ".ruby").exists():
        parser.error("use a pristine disposable fixture, not an app's active vault")
    options.note_count = sum(1 for path in source.rglob("*.md")
                             if not any(part.startswith(".") for part in path.relative_to(source).parts))
    apps = [("ruby", options.ruby), ("obsidian", options.obsidian)]
    if options.baseline:
        apps.append(("baseline", options.baseline))
    if options.only:
        apps = [(label, path) for label, path in apps if label == options.only]
    if not apps:
        parser.error("--only baseline requires --baseline")
    apps = [(label, path.resolve(strict=True)) for label, path in apps]
    result = {"notes": options.note_count, "warmup_s": options.warmup,
              "sample_s": options.seconds, "runs": []}

    work = Path(tempfile.mkdtemp(prefix="large-vault-desktop-"))
    print(f"Disposable run folders and logs: {work}", flush=True)
    original_runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    runtime = work / "runtime"
    runtime.mkdir(mode=0o700)
    environment = dict(os.environ, XDG_RUNTIME_DIR=str(runtime))
    environment.pop("DISPLAY", None)
    environment.pop("WAYLAND_DISPLAY", None)
    with contextlib.ExitStack() as stack:
        if options.virtual:
            environment["WAYLAND_DISPLAY"] = "wayland-benchmark"
            kwin_env = dict(environment, QT_QPA_PLATFORM="offscreen", XDG_CONFIG_HOME=str(work / "kwin-config"))
            compositor = stack.enter_context(subprocess_group(
                ["kwin_wayland", "--virtual", "--socket", "wayland-benchmark", "--width", "1680", "--height", "1050",
                 "--no-kactivities", "--no-global-shortcuts", "--no-lockscreen"], kwin_env, work / "kwin.log"))
            for _ in range(80):
                if (runtime / "wayland-benchmark").exists():
                    break
                if compositor.poll() is not None:
                    raise RuntimeError(f"Private KWin exited. See {work / 'kwin.log'}")
                time.sleep(0.1)
            else:
                raise RuntimeError("Private KWin did not start")
        else:
            environment["WAYLAND_DISPLAY"] = str(original_runtime / os.environ.get("WAYLAND_DISPLAY", "wayland-0"))
        for i in range(options.runs):
            for j in range(len(apps)):
                label, path = apps[(j + i) % len(apps)]
                run = run_app(label, path, source, environment, work / f"{i + 1}-{label}", options)
                result["runs"].append(dict(round=i + 1, **run))
                print(json.dumps(result["runs"][-1]), flush=True)
        write_json(work / "results.json", result)


if __name__ == "__main__":
    main()
