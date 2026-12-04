#!/usr/bin/env python3
"""Generate and validate a deterministic, disposable Markdown vault fixture."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


DEFAULT_NOTES = 25_000
DEFAULT_NOTE_BYTES = 2_048
BULKY_NOTE_BYTES = 4_096
NORMAL_LINK_OFFSETS = (1, 37, 997, 5003)
DENSE_LINK_OFFSETS = NORMAL_LINK_OFFSETS + (2, 11, 101, 251, 1009, 2503, 7507, 12011)
WIKI_LINK = re.compile(r"\[\[([^\]]+)\]\]")
SENTINEL = "Welcome.md"


def note_path(index: int) -> str:
    if index == 1:
        return SENTINEL
    nested_index = index - 2
    area = nested_index // 500
    collection = (nested_index // 50) % 10
    return f"Library/Area-{area:02d}/Collection-{collection:02d}/Note-{index:06d}.md"


def frontmatter(index: int) -> str:
    return (
        "---\n"
        f"id: fixture-{index:06d}\n"
        f"title: Field Note {index:06d}\n"
        f"created: 2026-01-{(index % 28) + 1:02d}\n"
        f"category: {(index // 50) % 10:02d}\n"
        f"tags: benchmark, knowledge, fieldwork\n"
        f"aliases: Field Note {index:06d}, Note {index:06d}\n"
        "---\n\n"
    )


def make_note(index: int, total: int, target_bytes: int, offsets: tuple[int, ...]) -> str:
    path = note_path(index)
    parent = Path(path).parent
    links = []
    used_targets = set()
    for offset in offsets:
        target_index = ((index - 1 + offset) % total) + 1
        while target_index == index or target_index in used_targets:
            target_index = (target_index % total) + 1
        used_targets.add(target_index)
        target_path = Path(note_path(target_index))
        if target_path.parent == parent:
            target = f"./{target_path.stem}"
        else:
            target = target_path.with_suffix("").as_posix()
        label = f"Field Note {target_index:06d}"
        links.append(f"[[{target}|{label}]]")

    content = (
        frontmatter(index)
        + f"# Field Note {index:06d}\n\n"
        + f"This is fixture note {index:06d}, a repeatable record for vault indexing, search, and graph measurements.\n\n"
        + f"Shared terms: observability retrieval graph latency knowledge-base fieldwork. Unique term: fixture-note-{index:06d}.\n\n"
        + "## Context\n\n"
        + "The team records a concise summary, supporting evidence, and a next action. Search the shared terms to compare notes; use the unique term to isolate this record. Unicode: café, naïve, 東京, Δ, and 🧭.\n\n"
        + "## Connections\n\n"
        + "\n".join(f"- {link}" for link in links)
        + "\n\n## Evidence\n\n"
        + f"Collection {((index - 1) // 50) % 10:02d} tracks recurring signals across adjacent notes. The observation remains useful when viewed beside its source, with provenance, practical constraints, and a short decision trail.\n"
    )

    padding = (
        "A recurring benchmark passage keeps note bodies substantial without relying on external files. "
        "It describes measurements, open questions, ownership, context, and follow-up in ordinary prose. "
    )
    while len(content.encode("utf-8")) < target_bytes:
        content += padding
    return content


def validate(root: Path, total: int, offsets: tuple[int, ...]) -> tuple[int, int]:
    files = sorted(root.rglob("*.md"))
    if len(files) != total:
        raise RuntimeError(f"expected {total} Markdown notes, found {len(files)}")

    counted_links = 0
    for path in files:
        content = path.read_text(encoding="utf-8")
        links = WIKI_LINK.findall(content)
        if len(links) != len(offsets):
            raise RuntimeError(f"{path.relative_to(root)} has {len(links)} wiki links; expected {len(offsets)}")
        resolved = set()
        source_rel = path.relative_to(root)
        for link in links:
            target = link.split("|", 1)[0].split("#", 1)[0].strip()
            target_path = Path(target)
            candidates = [source_rel.parent / target_path, target_path]
            match = None
            for candidate in candidates:
                candidate = root / candidate
                if candidate.is_file():
                    match = candidate
                    break
                if not candidate.suffix and candidate.with_suffix(".md").is_file():
                    match = candidate.with_suffix(".md")
                    break
            if match is None:
                raise RuntimeError(f"unresolved wiki link in {source_rel}: {target}")
            resolved.add(match)
        if len(resolved) != len(offsets):
            raise RuntimeError(f"{source_rel} does not link to {len(offsets)} distinct notes")
        counted_links += len(links)

    sentinel = root / SENTINEL
    if not sentinel.is_file():
        raise RuntimeError(f"sentinel note missing: {SENTINEL}")
    sentinel_content = sentinel.read_text(encoding="utf-8")
    if "id: fixture-000001" not in sentinel_content or "fixture-note-000001" not in sentinel_content:
        raise RuntimeError("sentinel note content did not match its expected metadata")
    if len(WIKI_LINK.findall(sentinel_content)) != len(offsets):
        raise RuntimeError("sentinel note has an unexpected link count")
    return len(files), counted_links


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Generate a deterministic disposable Markdown vault fixture.",
        epilog="Example: python3 scripts/benchmark_vault.py /tmp/ruby-vault-benchmark",
    )
    parser.add_argument("target", type=Path, help="new or empty directory for the fixture")
    parser.add_argument("--notes", type=int, default=DEFAULT_NOTES, help=f"note count (default: {DEFAULT_NOTES})")
    parser.add_argument("--link-dense", action="store_true", help="write 12 outbound links per note instead of 4")
    parser.add_argument("--bulky", action="store_true", help="target about 4 KiB per note instead of 2 KiB")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    offsets = DENSE_LINK_OFFSETS if args.link_dense else NORMAL_LINK_OFFSETS
    minimum_notes = len(offsets) + 1
    if args.notes < minimum_notes:
        print(f"error: --notes must be at least {minimum_notes} for the selected link mode", file=sys.stderr)
        return 2

    requested = args.target.expanduser()
    if requested.is_symlink():
        print("error: target must not be a symlink", file=sys.stderr)
        return 2
    if requested.exists():
        if not requested.is_dir():
            print("error: target exists and is not a directory", file=sys.stderr)
            return 2
        if any(requested.iterdir()):
            print("error: target directory must be empty; no files were changed", file=sys.stderr)
            return 2
        root = requested.resolve()
    else:
        root = requested.resolve()
        root.mkdir(parents=True)

    target_bytes = BULKY_NOTE_BYTES if args.bulky else DEFAULT_NOTE_BYTES
    try:
        for index in range(1, args.notes + 1):
            destination = root / note_path(index)
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_text(
                make_note(index, args.notes, target_bytes, offsets), encoding="utf-8", newline="\n"
            )
        note_count, link_count = validate(root, args.notes, offsets)
    except (OSError, RuntimeError) as error:
        print(f"error: fixture generation or validation failed: {error}", file=sys.stderr)
        print(f"partial output, if any, was preserved at {root}", file=sys.stderr)
        return 1

    size = sum(path.stat().st_size for path in root.rglob("*.md"))
    print(f"Fixture: {root}")
    print(f"Markdown notes: {note_count}")
    print(f"Outbound wiki links: {link_count} ({len(offsets)} per note)")
    print(f"Markdown bytes: {size} ({size / (1024 * 1024):.1f} MiB)")
    print(f"Welcome note: {SENTINEL} (included in the Markdown note count)")
    print(f"Sentinel checks: id=fixture-000001, unique term=fixture-note-000001, links={len(offsets)}")
    print(f"Regenerate in a fresh disposable directory: python3 scripts/benchmark_vault.py {root.parent / (root.name + '-copy')}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
