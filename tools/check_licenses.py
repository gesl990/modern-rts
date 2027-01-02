#!/usr/bin/env python3
"""Verify every non-generated file under assets/ is recorded in THIRD_PARTY_LICENSES.md.

Generated directories (icons, audio, fx, terrain previews, procedural GLB, etc.)
are produced by scripts in tools/ and need no third-party license entries.
Exits 1 when an unrecorded file is found.
"""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
LICENSES = ROOT / "THIRD_PARTY_LICENSES.md"

GENERATED_DIRS = (
    "assets/icons/",
    "assets/ui/icons/",
    "assets/models/glb/",
    "assets/models/units/",
    "assets/models/buildings/",
    "assets/audio/",
    "assets/fx/",
    "assets/terrain/",
    "assets/textures/terrain/",
    "assets/brand/",
)


def is_generated(rel: str) -> bool:
    return any(rel.startswith(prefix) for prefix in GENERATED_DIRS)


def recorded_paths() -> set[str]:
    if not LICENSES.is_file():
        return set()
    paths: set[str] = set()
    for raw in LICENSES.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line.startswith("|"):
            continue
        cells = [c.strip() for c in line.strip("|").split("|")]
        if len(cells) < 6 or set(cells[0]) <= {"-", ":", " "}:
            continue
        first = cells[0].strip("` ").strip()
        if first.lower() in {"文件路径", "path", "file"}:
            continue
        if first:
            paths.add(first)
    return paths


def main() -> int:
    if not ASSETS.is_dir():
        print("ERROR: assets/ directory not found", file=sys.stderr)
        return 1
    recorded = recorded_paths()
    missing: list[str] = []
    for f in sorted(ASSETS.rglob("*")):
        if not f.is_file():
            continue
        rel = f.relative_to(ROOT).as_posix()
        if is_generated(rel):
            continue
        if rel not in recorded:
            missing.append(rel)
    stale = sorted(p for p in recorded if not (ROOT / p).exists())

    if stale:
        for p in stale:
            print(f"WARN: {p} listed in THIRD_PARTY_LICENSES.md but file is missing")
    if missing:
        for p in missing:
            print(f"ERROR: {p} is not recorded in THIRD_PARTY_LICENSES.md", file=sys.stderr)
        print(f"License check failed: {len(missing)} unrecorded file(s).", file=sys.stderr)
        return 1
    print(f"License check passed: {len(recorded)} recorded entries, all non-generated assets covered.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
