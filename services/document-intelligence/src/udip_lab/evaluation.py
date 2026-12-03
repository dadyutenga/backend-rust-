"""OCR evaluation over the synthetic fixtures. Results are what docs/PHASE1_FINDINGS.md reports."""

from __future__ import annotations

import json
from pathlib import Path

from . import ocr
from .extract import extract, page_text, render

ROOT = Path(__file__).resolve().parents[4]
SOURCES = ROOT / "fixtures" / "source-documents"
FACTS = ROOT / "fixtures" / "expected-extractions"

TEXT_FIXTURES = ["invoice-en-ruled", "invoice-sw-grid"]
SCAN_FIXTURES = ["delivery-note-scan"]
DPIS = [100, 150, 200, 300]
SCAN_EXTRA_DPIS = [40, 60, 75]  # find where recognition breaks down on the degraded scan
LANGS = ["eng", "eng+swa"]


def _facts(name: str) -> dict:
    return json.loads((FACTS / f"{name}.facts.json").read_text())


def evaluate(dpis: list[int] = DPIS, langs: list[str] = LANGS) -> list[dict]:
    """One result per fixture x dpi x language."""
    results = []
    for name in TEXT_FIXTURES + SCAN_FIXTURES:
        data = (SOURCES / f"{name}.pdf").read_bytes()
        facts = _facts(name)
        reference = None if facts.get("scanned") else page_text(extract(data)["pages"][0])
        for dpi in sorted(set(dpis + (SCAN_EXTRA_DPIS if facts.get("scanned") else []))):
            png = render(data, dpi)[0]
            for lang in langs:
                found = ocr.words(png, dpi, lang)
                text = " ".join(w["text"] for w in found)
                results.append(
                    {
                        "fixture": name,
                        "kind": "scan" if facts.get("scanned") else "clean-render",
                        "dpi": dpi,
                        "lang": lang,
                        "words": len(found),
                        "mean_confidence": round(sum(w["confidence"] for w in found) / len(found), 1) if found else 0.0,
                        "string_recall": round(ocr.string_recall(facts["strings"], text), 3),
                        "word_recall": None if reference is None else round(ocr.word_recall(reference, text), 3),
                    }
                )
    return results


def table(results: list[dict]) -> str:
    header = f"{'fixture':<22}{'kind':<14}{'dpi':>5} {'lang':<9}{'words':>6}{'conf':>7}{'str-recall':>12}{'word-recall':>13}"
    lines = [header, "-" * len(header)]
    for r in results:
        wr = "-" if r["word_recall"] is None else f"{r['word_recall']:.3f}"
        lines.append(f"{r['fixture']:<22}{r['kind']:<14}{r['dpi']:>5} {r['lang']:<9}{r['words']:>6}{r['mean_confidence']:>7}{r['string_recall']:>12.3f}{wr:>13}")
    return "\n".join(lines)
