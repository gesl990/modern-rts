#!/usr/bin/env python3
"""
Build subsetted CJK font files for bundling with the game (SIL Open Font License).

Downloads/uses Noto Sans SC (Noto Sans CJK SC) Regular & Bold and keeps GB2312
level-1/2 Chinese characters + ASCII + punctuation so every Chinese label renders
crisply on Windows, macOS, Linux and mobile without system font dependencies.

Usage:
  python3 tools/subset_font.py --source-dir /path/to/noto-otf-dir
If --source-dir is omitted, looks in ./tools/font_src/ and /tmp/rts-fonts/.
Requires: fonttools (pip install fonttools)
"""

from __future__ import annotations

import argparse
import os
import shutil
from pathlib import Path

from fontTools import subset

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "assets" / "fonts"
OUT_DIR.mkdir(parents=True, exist_ok=True)


def full_charset() -> str:
    chars = set(chr(c) for c in range(32, 127))
    # All GB2312 characters (including 6763 Han characters) so runtime strings never miss glyphs.
    for hi in range(0xA1, 0xF8):
        for lo in range(0xA1, 0xFF):
            try:
                ch = bytes([hi, lo]).decode("gb2312")
                chars.add(ch)
            except UnicodeDecodeError:
                pass
    # Extra punctuation, arrows, math & symbols used in tactical HUD
    chars.update("，。！？；：、“”‘’（）【】《》—…·→←↑↓±×÷℃％＋－＝￥€★☆●○◆◇■□▲▼◀▶")
    # Also scan Rust sources for any non-ASCII characters used directly
    for rs in (ROOT / "src").rglob("*.rs"):
        text = rs.read_text(encoding="utf-8")
        for ch in text:
            if ord(ch) > 127:
                chars.add(ch)
    return "".join(sorted(chars))


def subset_one(src: Path, dst: Path, text: str):
    options = subset.Options()
    options.layout_features = ["*"]
    options.hinting = False
    options.desubroutinize = True
    options.name_IDs = [1, 2, 3, 4, 5, 6, 13, 14]
    font = subset.load_font(str(src), options)
    subsetter = subset.Subsetter(options)
    subsetter.populate(text=text)
    subsetter.subset(font)
    subset.save_font(font, str(dst), options)
    print(f"subset {src.name} -> {dst.name} ({dst.stat().st_size / 1024:.0f} KB)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--source-dir", default=None)
    args = ap.parse_args()
    candidates = [Path(args.source_dir)] if args.source_dir else [ROOT / "tools" / "font_src", Path("/tmp/rts-fonts")]
    src_dir = next((d for d in candidates if (d / "NotoSansSC-Regular.otf").exists()), None)
    if src_dir is None:
        raise SystemExit(
            "NotoSansSC-Regular.otf not found. Download NotoSansSC-Regular.otf and NotoSansSC-Bold.otf "
            "from https://github.com/notofonts/noto-cjk (SIL OFL) into tools/font_src/ and rerun."
        )
    text = full_charset()
    subset_one(src_dir / "NotoSansSC-Regular.otf", OUT_DIR / "ui_regular.otf", text)
    subset_one(src_dir / "NotoSansSC-Bold.otf", OUT_DIR / "ui_bold.otf", text)
    if (src_dir / "OFL.txt").exists():
        shutil.copyfile(src_dir / "OFL.txt", OUT_DIR / "OFL.txt")
    print("Font subsetting complete.")


if __name__ == "__main__":
    main()
