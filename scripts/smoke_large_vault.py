#!/usr/bin/env python3
"""Functional smoke tests for ruby-vault's agent CLI on a synthetic large vault."""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import tempfile
import time
from pathlib import Path


FOLDERS = 64
NOTES_PER_FOLDER = 400
TOTAL_NOTES = FOLDERS * NOTES_PER_FOLDER
TAG_EVERY = 10
LINK_EVERY = 25
MARKER = "ruby-vault-large-smoke-7f2c9a"
HUB = "F000/Twin.md"


def run(binary: Path, vault: Path, *args: str, input_text: str | None = None) -> dict:
    started = time.monotonic()
    result = subprocess.run(
        [str(binary), "agent", "--vault", str(vault), *args],
        text=True,
        input=input_text,
        capture_output=True,
        check=False,
    )
    elapsed = time.monotonic() - started
    if result.returncode:
        raise RuntimeError(
            f"{args!r} exited {result.returncode}: {result.stderr.strip()}"
        )
    try:
        payload = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise RuntimeError(f"{args!r} returned invalid JSON: {error}") from error
    if payload.get("api_version") != 1 or "data" not in payload:
        raise RuntimeError(f"{args!r} returned an unexpected envelope")
    return {"data": payload["data"], "elapsed_seconds": round(elapsed, 3)}


def make_fixture(vault: Path) -> dict:
    for folder_index in range(FOLDERS):
        folder = vault / f"F{folder_index:03d}"
        folder.mkdir(parents=True)
        for note_index in range(NOTES_PER_FOLDER):
            name = "Twin.md" if note_index == 0 else f"Note-{note_index - 1:03d}.md"
            path = folder / name
            absolute_index = folder_index * NOTES_PER_FOLDER + note_index
            title = f"Folder {folder_index:03d} note {note_index:03d}"
            lines = [f"# {title}"]
            if absolute_index % TAG_EVERY == 0:
                lines.append("#scale-smoke")
            if absolute_index == 1:
                lines.append(MARKER)
            if absolute_index and absolute_index % LINK_EVERY == 0:
                lines.append(f"[[{HUB}]]")
            if absolute_index == 0:
                lines.extend(("[[F001/Note-000.md]]", "[[F002/Note-001.md]]"))
            path.write_text("\n\n".join(lines) + "\n", encoding="utf-8")
    return {
        "notes": TOTAL_NOTES,
        "folders": FOLDERS,
        "duplicate_basename": "Twin.md",
        "duplicate_basename_count": FOLDERS,
        "tagged_notes": (TOTAL_NOTES + TAG_EVERY - 1) // TAG_EVERY,
        "hub_incoming_links": (TOTAL_NOTES - 1) // LINK_EVERY,
        "hub_outgoing_links": 2,
    }


def smoke(binary: Path, vault: Path) -> dict:
    checks = {}

    first = run(binary, vault, "list")
    data = first["data"]
    assert data["total"] == TOTAL_NOTES, data["total"]
    assert len(data["notes"]) == 100, len(data["notes"])
    assert data["next_offset"] == 100, data["next_offset"]
    tagged_in_page = [note for note in data["notes"] if "scale-smoke" in note["tags"]]
    assert len(tagged_in_page) == 10, len(tagged_in_page)
    checks["list_first_page"] = {
        "total": data["total"],
        "page_size": len(data["notes"]),
        "tagged_notes_in_page": len(tagged_in_page),
        "next_offset": data["next_offset"],
        "elapsed_seconds": first["elapsed_seconds"],
    }

    second = run(binary, vault, "list", "100")
    page = second["data"]
    assert page["total"] == TOTAL_NOTES, page["total"]
    assert len(page["notes"]) == 100, len(page["notes"])
    first_paths = {note["path"] for note in data["notes"]}
    second_paths = {note["path"] for note in page["notes"]}
    assert first_paths.isdisjoint(second_paths), "list pages overlap"
    checks["list_second_page"] = {
        "page_size": len(page["notes"]),
        "disjoint_from_first": True,
        "elapsed_seconds": second["elapsed_seconds"],
    }

    search = run(binary, vault, "search", MARKER)
    hits = search["data"]["hits"]
    assert len(hits) == 1, len(hits)
    assert hits[0]["path"] == "F000/Note-000.md", hits[0]
    assert MARKER in hits[0]["snippet"], hits[0]
    checks["unique_search"] = {
        "hits": len(hits),
        "path": hits[0]["path"],
        "elapsed_seconds": search["elapsed_seconds"],
    }

    show = run(binary, vault, "show", HUB)
    shown = show["data"]
    assert shown["path"] == HUB, shown["path"]
    assert len(shown["tags"]) == 1 and shown["tags"][0] == "scale-smoke", shown["tags"]
    checks["show"] = {
        "path": shown["path"],
        "tags": shown["tags"],
        "headings": len(shown["headings"]),
        "elapsed_seconds": show["elapsed_seconds"],
    }

    original = (vault / HUB).read_text(encoding="utf-8")
    draft = original + "\nDraft-only change.\n"
    proposal = run(
        binary,
        vault,
        "propose",
        HUB,
        shown["revision"],
        "Large-vault smoke proposal",
        input_text=draft,
    )
    assert proposal["data"]["state"] == "pending", proposal["data"]
    proposal_files = list((vault / ".ruby/inbox").glob("*.json"))
    assert len(proposal_files) == 1, len(proposal_files)
    proposal_payload = json.loads(proposal_files[0].read_text(encoding="utf-8"))
    assert proposal_payload["after"] == draft
    assert (vault / HUB).read_text(encoding="utf-8") == original
    checks["proposal"] = {
        "state": proposal["data"]["state"],
        "inbox_files": len(proposal_files),
        "original_note_unchanged": True,
        "elapsed_seconds": proposal["elapsed_seconds"],
    }

    context = run(binary, vault, "context", HUB)
    ctx = context["data"]
    assert ctx["note"]["path"] == HUB
    assert ctx["incoming_total"] == (TOTAL_NOTES - 1) // LINK_EVERY, ctx["incoming_total"]
    assert len(ctx["incoming"]) == 20, len(ctx["incoming"])
    assert ctx["outgoing_total"] == 2, ctx["outgoing_total"]
    assert len(ctx["outgoing"]) == 2, len(ctx["outgoing"])
    checks["context"] = {
        "incoming_total": ctx["incoming_total"],
        "incoming_returned": len(ctx["incoming"]),
        "outgoing_total": ctx["outgoing_total"],
        "outgoing_paths": [note["path"] for note in ctx["outgoing"]],
        "elapsed_seconds": context["elapsed_seconds"],
    }

    twin_page = run(binary, vault, "list", "25599")
    twins = [note for note in twin_page["data"]["notes"] if Path(note["path"]).name == "Twin.md"]
    assert len(twin_page["data"]["notes"]) == 1
    assert twins[0]["path"] == "F063/Twin.md", twins
    checks["duplicate_basenames"] = {
        "fixture_count": FOLDERS,
        "last_duplicate_path_listed": twins[0]["path"],
        "page_size": len(twin_page["data"]["notes"]),
        "elapsed_seconds": twin_page["elapsed_seconds"],
    }
    return checks


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--binary",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "target/release/ruby-vault",
        help="existing ruby-vault executable (default: target/release/ruby-vault)",
    )
    parser.add_argument("--keep", action="store_true", help="retain the generated /tmp vault")
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file():
        parser.error(f"binary does not exist: {binary}")

    vault = Path(tempfile.mkdtemp(prefix="ruby-vault-large-smoke-"))
    try:
        fixture = make_fixture(vault)
        checks = smoke(binary, vault)
        print(json.dumps({"result": "PASS", "binary": str(binary), "fixture": fixture,
                          "checks": checks, "vault": str(vault) if args.keep else "removed"}, indent=2))
    except Exception as error:
        print(json.dumps({"result": "FAIL", "error": str(error), "vault": str(vault)}, indent=2))
        return 1
    finally:
        if not args.keep:
            shutil.rmtree(vault, ignore_errors=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
