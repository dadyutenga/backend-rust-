import pytest
from conftest import facts, read

from udip_lab import ocr
from udip_lab.extract import render

pytestmark = pytest.mark.skipif(not ocr.available(), reason="tesseract is not installed")


def test_word_and_string_recall():
    assert ocr.word_recall("a b b c", "b a c") == 0.75
    assert ocr.word_recall("", "anything") == 1.0
    assert ocr.string_recall(["Total 10", "VAT"], "the  Total\n10 is") == 0.5


def test_scanned_delivery_note_is_read_at_a_normal_resolution():
    (png,) = render(read("delivery-note-scan"), 150)
    found = ocr.words(png, 150, "eng")
    text = " ".join(w["text"] for w in found)
    assert ocr.string_recall(facts("delivery-note-scan")["strings"], text) == 1.0
    assert sum(w["confidence"] for w in found) / len(found) > 85


def test_word_boxes_are_in_points_near_where_the_text_was_drawn():
    (png,) = render(read("delivery-note-scan"), 150)
    title = next(w for w in ocr.words(png, 150, "eng") if w["text"] == "DELIVERY")
    x0, y0, x1, y1 = title["bbox"]
    # Drawn at x=40pt, baseline y=60pt, size 20, about 96pt wide (the scan is skewed 0.6 degrees).
    assert 36 <= x0 <= 46 and 40 <= y0 <= 62 and 50 <= y1 <= 70 and 125 <= x1 <= 145


def test_swahili_language_data_is_available():
    assert {"eng", "swa"} <= ocr.languages()
