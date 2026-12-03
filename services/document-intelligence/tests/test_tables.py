import pytest
from conftest import NAMES, facts

from udip_lab import tables


def span(text, x0, x1, baseline):
    return {"text": text, "bbox": [x0, baseline - 8, x1, baseline + 2], "origin": [x0, baseline]}


def shapes(found):
    return [(t["rows"], [c["align"] for c in t["columns"]]) for t in found]


@pytest.mark.parametrize("name", ["invoice-en-ruled", "invoice-sw-grid"])
def test_single_page_invoices_are_found_by_both_signals(models, name):
    page = models[name]["pages"][0]
    ruled, aligned = tables.detect_ruled(page), tables.detect_aligned(page)
    expected = facts(name)["table"]
    for found in (ruled, aligned):
        assert shapes(found) == [(expected["rows"] + 1, ["left", "right", "right", "right"])]
    assert [round(v) for v in ruled[0]["bbox"]] == [40, 200, 555, 342]


def test_borderless_table_is_only_found_by_alignment(models):
    page = models["quotation-borderless"]["pages"][0]
    assert tables.detect_ruled(page) == []
    assert shapes(tables.detect_aligned(page)) == [(6, ["left", "right", "right", "right"])]


def test_multipage_table_is_found_on_every_page_with_a_repeated_header(models):
    pages = models["invoice-multipage"]["pages"]
    per_page = [tables.detect_ruled(p) for p in pages]
    assert [[t["rows"] for t in found] for found in per_page] == [[25], [25], [13]]
    assert sum(t["rows"] - 1 for found in per_page for t in found) == facts("invoice-multipage")["table"]["rows"]

    headers = {tables.header_text(p, found[0]) for p, found in zip(pages, per_page)}
    assert headers == {"Description Qty Unit price Amount"}


@pytest.mark.parametrize("name", ["receipt-narrow", "delivery-note-scan"])
def test_no_table_is_invented(models, name):
    for page in models[name]["pages"]:
        assert tables.detect_ruled(page) + tables.detect_aligned(page) == []


def test_right_aligned_numbers_of_equal_width_do_not_create_a_second_column():
    # Equal-width numbers share a left edge as well as a right edge; one column must come out.
    rows = [
        [span("Item", 10, 40, y), span("1,000.00", 100, 144, y), span("A", 200, 208, y)] for y in (100, 120, 140, 160)
    ]
    found = tables.columns(rows)
    assert [(c["align"], c["x"]) for c in found] == [("left", 10.0), ("right", 144.0), ("left", 200.0)]


def test_rows_ignore_block_structure():
    page = {"blocks": [{"lines": [{"spans": [span("b", 100, 110, 50.5)]}]}, {"lines": [{"spans": [span("a", 10, 20, 50)]}]}]}
    assert [[s["text"] for s in row] for row in tables.rows(page)] == [["a", "b"]]


def test_clusters_are_bounded_by_total_spread_not_chained():
    # 0, 2.5, 5, 7.5 are each within 3 of the next, but they are not one anchor.
    found = tables._cluster([0, 2.5, 5, 7.5], 3.0)
    assert [sorted(members) for _, members in found] == [[0, 1], [2, 3]]
