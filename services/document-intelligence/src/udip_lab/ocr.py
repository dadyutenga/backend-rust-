"""OCR with the Tesseract command-line tool, plus the metrics used to evaluate it."""

from __future__ import annotations

import csv
import io
import shutil
import subprocess
import tempfile
from pathlib import Path


def available() -> bool:
    return shutil.which("tesseract") is not None


def languages() -> set[str]:
    out = subprocess.run(["tesseract", "--list-langs"], capture_output=True, text=True).stdout
    return {line.strip() for line in out.splitlines()[1:] if line.strip()}


def words(png: bytes, dpi: int, lang: str = "eng+swa", psm: int = 4) -> list[dict]:
    """Recognised words with confidence and a bounding box in points (top-left origin)."""
    with tempfile.TemporaryDirectory(prefix="udip-ocr-") as scratch:
        source = Path(scratch) / "page.png"
        source.write_bytes(png)
        done = subprocess.run(
            ["tesseract", str(source), "stdout", "-l", lang, "--psm", str(psm), "--dpi", str(dpi), "tsv"],
            capture_output=True,
            text=True,
            timeout=120,
            check=True,
        )
    scale = 72 / dpi
    found = []
    for row in csv.DictReader(io.StringIO(done.stdout), delimiter="\t", quoting=csv.QUOTE_NONE):
        text = (row.get("text") or "").strip()
        if row.get("level") != "5" or not text or float(row["conf"]) < 0:
            continue
        left, top, width, height = (int(row[k]) for k in ("left", "top", "width", "height"))
        found.append(
            {
                "text": text,
                "confidence": float(row["conf"]),
                "bbox": [round(v * scale, 2) for v in (left, top, left + width, top + height)],
            }
        )
    return found


def normalize(text: str) -> str:
    return " ".join(text.split())


def word_recall(reference: str, recognised: str) -> float:
    """Share of the reference's words (as a multiset) that the recogniser also produced.

    Order-insensitive on purpose: OCR and the PDF text layer disagree on reading order, which
    would otherwise dominate a character-level distance.
    """
    from collections import Counter

    ref, hyp = Counter(normalize(reference).split()), Counter(normalize(recognised).split())
    total = sum(ref.values())
    return sum((ref & hyp).values()) / total if total else 1.0


def string_recall(expected: list[str], recognised_text: str) -> float:
    """Share of expected strings found verbatim (whitespace-normalised) in the recognised text."""
    haystack = normalize(recognised_text)
    return sum(normalize(s) in haystack for s in expected) / len(expected)
