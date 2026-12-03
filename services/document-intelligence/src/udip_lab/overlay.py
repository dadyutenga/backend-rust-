"""Draw extraction results over a rendered page: the Phase 1 inspection tool."""

from __future__ import annotations

import io

from PIL import Image, ImageDraw

COLORS = {"text": (30, 100, 220), "drawing": (240, 140, 0), "rule": (220, 40, 40), "image": (200, 0, 200), "table": (0, 160, 70)}


def draw(png: bytes, page: dict, tables: list[dict], dpi: int) -> bytes:
    scale = dpi / 72
    image = Image.open(io.BytesIO(png)).convert("RGB")
    pen = ImageDraw.Draw(image)

    def box(bbox: list[float], key: str, width: int = 1) -> None:
        pen.rectangle([v * scale for v in bbox], outline=COLORS[key], width=width)

    for block in page["blocks"]:
        for line in block["lines"]:
            for span in line["spans"]:
                box(span["bbox"], "text")
    for drawing in page["drawings"]:
        box(drawing["bbox"], "rule" if drawing["rule"] else "drawing")
    for picture in page["images"]:
        box(picture["bbox"], "image", 2)
    for table in tables:
        box(table["bbox"], "table", 3)

    out = io.BytesIO()
    image.save(out, "PNG")
    return out.getvalue()
