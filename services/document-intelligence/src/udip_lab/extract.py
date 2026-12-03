"""PyMuPDF extraction into the normalized page model.

The model contains no PyMuPDF types, so the extractor can be replaced without touching the stages
that consume it. Coordinates are points with the origin at the top-left of the page.
"""

from __future__ import annotations

import hashlib
import re
from typing import Any

import pymupdf

from . import MODEL_VERSION
from .errors import InputRejected
from .intake import DEFAULT_LIMITS, Limits, check_size, sniff

pymupdf.TOOLS.mupdf_display_errors(False)

_SUBSET_PREFIX = re.compile(r"^[A-Z]{6}\+")
_RULE_THICKNESS = 1.5  # points; thinner filled rectangles are rules, not boxes
_SCAN_COVERAGE = 0.8  # share of the page one image must cover to call the page scanned


def _round(values, places: int = 2) -> list[float]:
    return [round(float(v), places) for v in values]


def _hex(color: int) -> str:
    return f"#{color & 0xFFFFFF:06x}"


def _hex_float(color) -> str | None:
    if color is None:
        return None
    return "#" + "".join(f"{round(c * 255):02x}" for c in color[:3])


def open_document(data: bytes, limits: Limits = DEFAULT_LIMITS) -> pymupdf.Document:
    """Open validated input as a PDF document, converting images to a one-page PDF."""
    check_size(data, limits)
    kind = sniff(data)
    try:
        doc = pymupdf.open(stream=data, filetype=kind)
        if kind != "pdf":
            doc = pymupdf.open("pdf", doc.convert_to_pdf())
    except Exception as error:  # MuPDF raises several unrelated exception types for bad input
        raise InputRejected("corrupt", f"The file could not be parsed: {error}") from error

    if doc.needs_pass:
        raise InputRejected("encrypted", "The document is password protected.")
    if doc.page_count == 0:
        raise InputRejected("corrupt", "The document has no pages.")
    if doc.page_count > limits.max_pages:
        raise InputRejected("too_many_pages", f"The document has more than {limits.max_pages} pages.")
    for page in doc:
        if max(page.rect.width, page.rect.height) > limits.max_page_points:
            raise InputRejected("page_too_large", "A page is larger than the supported size.")
    return doc


def font_info(raw_name: str, flags: int) -> dict[str, Any]:
    name = _SUBSET_PREFIX.sub("", raw_name)
    lowered = name.lower()
    return {
        "name": name,
        "subset": bool(_SUBSET_PREFIX.match(raw_name)),
        "bold": bool(flags & 16) or any(word in lowered for word in ("bold", "black", "heavy")),
        "italic": bool(flags & 2) or any(word in lowered for word in ("italic", "oblique")),
        "monospace": bool(flags & 8) or any(word in lowered for word in ("mono", "courier", "cour")),
    }


def _text_blocks(page: pymupdf.Page) -> list[dict]:
    blocks = []
    for number, block in enumerate(page.get_text("dict")["blocks"]):
        if block["type"] != 0:
            continue
        lines = []
        for line in block["lines"]:
            spans = [
                {
                    "text": span["text"],
                    "bbox": _round(span["bbox"]),
                    "origin": _round(span["origin"]),
                    "size": round(span["size"], 2),
                    "color": _hex(span["color"]),
                    "font": font_info(span["font"], span["flags"]),
                }
                for span in line["spans"]
                if span["text"].strip()
            ]
            if spans:
                lines.append({"bbox": _round(line["bbox"]), "spans": spans})
        if lines:
            blocks.append({"id": f"b{number}", "bbox": _round(block["bbox"]), "lines": lines})
    return blocks


def _drawings(page: pymupdf.Page) -> list[dict]:
    drawings = []
    for d in page.get_drawings():
        items = d["items"]
        kinds = {item[0] for item in items}
        rect = d["rect"]
        if kinds == {"l"} and len(items) == 1:
            kind = "line"
        elif kinds <= {"re", "qu"} and len(items) == 1:
            kind = "rect"
        else:
            kind = "path"
        drawings.append(
            {
                "kind": kind,
                "bbox": _round(rect),
                "stroke": _hex_float(d.get("color")),
                "fill": _hex_float(d.get("fill")),
                "width": round(d.get("width") or 0.0, 2),
                "rule": kind in ("line", "rect") and min(rect.width, rect.height) <= _RULE_THICKNESS,
                "dashed": bool(d.get("dashes") and d["dashes"] not in ("[] 0", "")),
            }
        )
    return drawings


def _images(doc: pymupdf.Document, page: pymupdf.Page) -> list[dict]:
    images = []
    for info in page.get_image_info(xrefs=True):
        entry = {"bbox": _round(info["bbox"]), "width_px": info["width"], "height_px": info["height"], "sha256": None}
        if info.get("xref"):
            try:
                entry["sha256"] = hashlib.sha256(doc.extract_image(info["xref"])["image"]).hexdigest()
            except Exception:
                pass
        images.append(entry)
    return images


def _fonts(page: pymupdf.Page) -> list[dict]:
    return [
        {"name": _SUBSET_PREFIX.sub("", basefont), "type": font_type, "embedded": ext != "n/a"}
        for _xref, ext, font_type, basefont, _name, _enc in page.get_fonts()
    ]


def _kind(page: pymupdf.Page, has_text: bool, images: list[dict]) -> str:
    area = page.rect.width * page.rect.height
    covers = any((i["bbox"][2] - i["bbox"][0]) * (i["bbox"][3] - i["bbox"][1]) >= _SCAN_COVERAGE * area for i in images)
    if covers and not has_text:
        return "scanned"
    if covers:
        return "mixed"
    return "text" if has_text else "empty"


def extract(data: bytes, *, filename: str | None = None, limits: Limits = DEFAULT_LIMITS) -> dict:
    doc = open_document(data, limits)
    pages = []
    for page in doc:
        blocks = _text_blocks(page)
        images = _images(doc, page)
        has_text = bool(blocks)
        pages.append(
            {
                "number": page.number + 1,
                "width": round(page.rect.width, 2),
                "height": round(page.rect.height, 2),
                "unit": "pt",
                "rotation": page.rotation,
                "kind": _kind(page, has_text, images),
                "fonts": _fonts(page),
                "blocks": blocks,
                "drawings": _drawings(page),
                "images": images,
            }
        )
    return {
        "model": MODEL_VERSION,
        "source": {
            "sha256": hashlib.sha256(data).hexdigest(),
            "file_name": filename,
            "media_type": {"pdf": "application/pdf", "png": "image/png", "jpeg": "image/jpeg"}[sniff(data)],
            "page_count": len(pages),
            "extractor": {"name": "pymupdf", "version": pymupdf.VersionBind},
        },
        "pages": pages,
    }


def render(data: bytes, dpi: int = 144, *, limits: Limits = DEFAULT_LIMITS) -> list[bytes]:
    """Render every page to PNG, refusing renders that would exceed the pixel budget."""
    doc = open_document(data, limits)
    scale = dpi / 72
    images = []
    for page in doc:
        if page.rect.width * scale * page.rect.height * scale > limits.max_render_pixels:
            raise InputRejected("page_too_large", "The page would render above the pixel limit.")
        images.append(page.get_pixmap(dpi=dpi, alpha=False).tobytes("png"))
    return images


def page_text(page_model: dict) -> str:
    """The page's text in reading order of the extractor, one line per line."""
    return "\n".join(
        " ".join(span["text"] for span in line["spans"]) for block in page_model["blocks"] for line in block["lines"]
    )
