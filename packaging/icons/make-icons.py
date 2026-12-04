#!/usr/bin/env python3
"""Generate the Windows .ico and macOS .icns from the PNG sources.

Requires Pillow:  pip install pillow

Run from the repository root:
    python packaging/icons/make-icons.py
"""

from __future__ import annotations

import struct
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
ICONS = ROOT / "assets" / "icons"
OUT_WIN = ROOT / "packaging" / "windows"
OUT_MAC = ROOT / "packaging" / "macos"

ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]

# ICNS entry types for PNG payloads.
ICNS_TYPES = {
    16: b"icp4",
    32: b"icp5",
    64: b"icp6",
    128: b"ic07",
    256: b"ic08",
    512: b"ic09",
    1024: b"ic10",
}


def load(size: int) -> Image.Image:
    exact = ICONS / f"focus-mode-{size}.png"
    if exact.exists():
        return Image.open(exact).convert("RGBA")
    # Upscale the largest available source for sizes we do not ship.
    sources: list[tuple[int, Path]] = []
    for path in ICONS.glob("focus-mode-*.png"):
        try:
            sources.append((int(path.stem.rsplit("-", 1)[-1]), path))
        except ValueError:
            continue
    _, source = max(sources)
    return Image.open(source).convert("RGBA").resize((size, size), Image.LANCZOS)


def png_bytes(image: Image.Image) -> bytes:
    from io import BytesIO

    buf = BytesIO()
    image.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def make_ico() -> None:
    entries = []
    payloads = []
    offset = 6 + 16 * len(ICO_SIZES)
    for size in ICO_SIZES:
        data = png_bytes(load(size))
        width = 0 if size >= 256 else size
        entries.append(
            struct.pack(
                "<BBBBHHII",
                width,
                width,
                0,
                0,
                1,
                32,
                len(data),
                offset,
            )
        )
        payloads.append(data)
        offset += len(data)

    out = OUT_WIN / "focus-mode.ico"
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("wb") as fh:
        fh.write(struct.pack("<HHH", 0, 1, len(ICO_SIZES)))
        for entry in entries:
            fh.write(entry)
        for data in payloads:
            fh.write(data)
    print(f"wrote {out.relative_to(ROOT)} ({out.stat().st_size} bytes)")


def make_icns() -> None:
    entries = []
    for size, kind in sorted(ICNS_TYPES.items()):
        data = png_bytes(load(size))
        entries.append(kind + struct.pack(">I", len(data) + 8) + data)

    body = b"".join(entries)
    out = OUT_MAC / "focus-mode.icns"
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("wb") as fh:
        fh.write(b"icns" + struct.pack(">I", len(body) + 8) + body)
    print(f"wrote {out.relative_to(ROOT)} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    make_ico()
    make_icns()
