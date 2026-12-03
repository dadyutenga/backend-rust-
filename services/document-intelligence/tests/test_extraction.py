import json
from pathlib import Path

import pytest
from conftest import NAMES, facts, read
from jsonschema import Draft202012Validator, FormatChecker

from udip_lab.extract import extract, page_text

SCHEMA = json.loads((Path(__file__).resolve().parents[1] / "schemas" / "page-model-0.1.schema.json").read_text())


def all_spans(page):
    return [s for b in page["blocks"] for line in b["lines"] for s in line["spans"]]


def test_there_are_fixtures_for_every_case():
    assert len(NAMES) == 6


@pytest.mark.parametrize("name", NAMES)
def test_page_model_matches_its_schema(models, name):
    Draft202012Validator.check_schema(SCHEMA)
    errors = list(Draft202012Validator(SCHEMA, format_checker=FormatChecker()).iter_errors(models[name]))
    assert errors == []


@pytest.mark.parametrize("name", NAMES)
def test_page_count_size_and_text_match_the_facts(models, name):
    expected, model = facts(name), models[name]
    assert model["source"]["page_count"] == expected["pages"] == len(model["pages"])
    for page in model["pages"]:
        assert [page["width"], page["height"]] == [float(v) for v in expected["page_size"]]

    text = " ".join(page_text(p) for p in model["pages"])
    if expected.get("scanned"):
        assert text == "", "a scan has no text layer"
    else:
        missing = [s for s in expected["strings"] if s not in text]
        assert missing == []


def test_scanned_pdf_is_recognised_as_an_image_only_page(models):
    page = models["delivery-note-scan"]["pages"][0]
    assert page["kind"] == "scanned"
    assert page["blocks"] == []
    (image,) = page["images"]
    assert image["bbox"] == pytest.approx([0.0, 0.0, 595.0, 842.0], abs=0.5)
    assert image["sha256"] and image["width_px"] > 800


def test_text_documents_are_classified_as_text(models):
    assert {p["kind"] for n in NAMES if n != "delivery-note-scan" for p in models[n]["pages"]} == {"text"}


def test_font_style_size_and_color_are_recovered_exactly(models):
    page = models["invoice-en-ruled"]["pages"][0]
    title = next(s for s in all_spans(page) if s["text"] == "Mwanga Traders Ltd")
    assert (title["font"]["name"], title["font"]["bold"], title["size"], title["color"]) == ("Helvetica-Bold", True, 20.0, "#087a52")

    body = next(s for s in all_spans(page) if s["text"] == "Kilimo Bora Cooperative")
    assert (body["font"]["bold"], body["size"], body["color"]) == (False, 11.0, "#202020")


def test_filled_shapes_and_rules_are_distinguished(models):
    drawings = models["invoice-en-ruled"]["pages"][0]["drawings"]
    banner, header = (d for d in drawings if d["kind"] == "rect")
    assert banner["fill"] == header["fill"] == "#087a52"
    assert not banner["rule"]
    rules = [d for d in drawings if d["rule"]]
    assert len(rules) == 6 and all(d["stroke"] == "#dddddd" for d in rules[:5])


def test_embedded_fonts_are_reported_as_subsets(models):
    en = models["invoice-en-ruled"]["pages"][0]["fonts"]
    sw = models["invoice-sw-grid"]["pages"][0]["fonts"]
    assert not any(f["embedded"] for f in en)
    assert sw and all(f["embedded"] for f in sw)
    # Names are whatever the font file declares ("Book" is a style, not part of a family name), so
    # mapping to a family later needs normalisation. The page font list and the spans agree.
    assert {f["name"] for f in sw} == {"DejaVu Sans Book", "DejaVu Sans Bold"}
    span = next(s for s in all_spans(models["invoice-sw-grid"]["pages"][0]) if s["text"] == "ANKARA")
    assert span["font"]["name"] == "DejaVu Sans Bold" and span["font"]["bold"]


def test_swahili_text_survives_extraction(models):
    text = page_text(models["invoice-sw-grid"]["pages"][0])
    for phrase in ("Namba ya ankara", "Jumla kuu", "Saruji mfuko wa kilo 50", "Asante kwa biashara yako"):
        assert phrase in text


def test_monospace_receipt_and_dashed_separators(models):
    page = models["receipt-narrow"]["pages"][0]
    assert all(s["font"]["monospace"] for s in all_spans(page))
    assert sum(d["dashed"] for d in page["drawings"]) == 2


def test_multipage_invoice_keeps_page_order_and_numbers(models):
    pages = models["invoice-multipage"]["pages"]
    assert [p["number"] for p in pages] == [1, 2, 3]
    assert "Page 2 of 3" in page_text(pages[1])
    assert "Line item 060" in page_text(pages[2])


def test_image_input_becomes_a_one_page_scan(tmp_path):
    import io

    from PIL import Image

    out = io.BytesIO()
    Image.new("RGB", (300, 200), "white").save(out, "PNG")
    model = extract(out.getvalue(), filename="scan.png")
    assert model["source"]["media_type"] == "image/png"
    assert [p["kind"] for p in model["pages"]] == ["scanned"]
