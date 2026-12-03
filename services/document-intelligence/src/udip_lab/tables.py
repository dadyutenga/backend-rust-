"""Table-detection experiments over the normalized page model.

Two independent signals are measured so Phase 1 can say which one works when:

* ruled: horizontal edges (rules and the edges of wide filled rectangles) that share an x-extent;
* aligned: runs of text rows whose spans fall on shared left or right x positions.

These are deliberately simple heuristics, not the Phase 3 reconstruction logic.
"""

from __future__ import annotations

import re
from typing import Iterable

ROW_TOLERANCE = 2.0  # points: spans whose baselines differ by less are on the same row
X_TOLERANCE = 3.0  # points: x positions closer than this are the same anchor
MIN_EDGES = 3
MAX_EDGE_GAP = 60.0  # points: a larger vertical gap starts a new ruled cluster
MIN_ROW_SPANS = 3
MIN_COLUMN_SHARE = 0.6


def _spans(page: dict) -> list[dict]:
    return [
        span
        for block in page["blocks"]
        for line in block["lines"]
        for span in line["spans"]
    ]


def rows(page: dict) -> list[list[dict]]:
    """Group every span on the page into visual rows by baseline, ignoring block structure."""
    ordered = sorted(_spans(page), key=lambda s: (s["origin"][1], s["bbox"][0]))
    grouped: list[list[dict]] = []
    for span in ordered:
        if grouped and abs(grouped[-1][0]["origin"][1] - span["origin"][1]) <= ROW_TOLERANCE:
            grouped[-1].append(span)
        else:
            grouped.append([span])
    return [sorted(row, key=lambda s: s["bbox"][0]) for row in grouped]


def _cluster(values: Iterable[float], tolerance: float) -> list[tuple[float, list[int]]]:
    """Cluster sorted (value, index) pairs; returns (center, member indexes)."""
    ordered = sorted(enumerate(values), key=lambda pair: pair[1])
    clusters: list[list[tuple[int, float]]] = []
    for index, value in ordered:
        # Bound the whole cluster's spread, not the gap to the previous value: chaining merges the
        # scattered left edges of right-aligned numbers into a false column.
        if clusters and value - clusters[-1][0][1] <= tolerance:
            clusters[-1].append((index, value))
        else:
            clusters.append([(index, value)])
    return [(sum(v for _, v in c) / len(c), [i for i, _ in c]) for c in clusters]


_NUMERIC = re.compile(r"^[\d\s.,%+()-]+$")


def columns(table_rows: list[list[dict]]) -> list[dict]:
    """Find x anchors shared by most rows; each is a column with an alignment."""
    spans = [span for row in table_rows for span in row]
    row_of = [r for r, row in enumerate(table_rows) for _ in row]
    found = []
    for align, edge in (("left", 0), ("right", 2)):
        for center, members in _cluster((s["bbox"][edge] for s in spans), X_TOLERANCE):
            rows_hit = {row_of[i] for i in members}
            if len(rows_hit) >= max(3, MIN_COLUMN_SHARE * len(table_rows)):
                numeric = sum(bool(_NUMERIC.match(spans[i]["text"])) for i in members) >= 0.8 * len(members)
                # On a tie (every span the same width) numbers read as right aligned, text as left.
                plausible = (align == "right") == numeric
                found.append({"align": align, "x": round(center, 2), "members": frozenset(members), "plausible": plausible})

    # Equal-width numbers in a proportional font share a left edge even when the column is right
    # aligned, so one column can yield both anchors. Keep the anchor with more members and drop any
    # anchor whose members the winner already covers.
    found.sort(key=lambda c: (-len(c["members"]), not c["plausible"], c["x"]))
    kept: list[dict] = []
    for column in found:
        covered = any(len(k["members"] & column["members"]) >= 0.8 * len(column["members"]) for k in kept)
        if not covered:
            kept.append(column)
    kept.sort(key=lambda c: c["x"])
    return [{"align": c["align"], "x": c["x"]} for c in kept]


def _horizontal_edges(page: dict) -> list[tuple[float, float, float]]:
    edges = []
    for d in page["drawings"]:
        x0, y0, x1, y1 = d["bbox"]
        if d["rule"] and x1 - x0 > y1 - y0:
            edges.append((round((y0 + y1) / 2, 2), x0, x1))
        elif d["kind"] == "rect" and not d["rule"] and x1 - x0 >= 100:
            edges.extend([(y0, x0, x1), (y1, x0, x1)])
    return edges


def ruled_regions(page: dict) -> list[dict]:
    """Clusters of three or more horizontal edges with the same x-extent, close together vertically."""
    edges = sorted(_horizontal_edges(page), key=lambda e: e[0])
    groups: list[list[tuple[float, float, float]]] = []
    for edge in edges:
        for group in groups:
            reference = group[0]
            if abs(edge[1] - reference[1]) <= X_TOLERANCE and abs(edge[2] - reference[2]) <= X_TOLERANCE and edge[0] - group[-1][0] <= MAX_EDGE_GAP:
                group.append(edge)
                break
        else:
            groups.append([edge])
    regions = []
    for group in groups:
        if len({e[0] for e in group}) >= MIN_EDGES:
            regions.append({"bbox": [min(e[1] for e in group), group[0][0], max(e[2] for e in group), group[-1][0]], "edges": len(group)})
    return regions


def _within(row: list[dict], bbox: list[float]) -> bool:
    return all(bbox[0] - X_TOLERANCE <= s["bbox"][0] and s["bbox"][2] <= bbox[2] + X_TOLERANCE for s in row) and bbox[1] - 1 <= row[0]["origin"][1] <= bbox[3] + 1


def detect_ruled(page: dict) -> list[dict]:
    tables = []
    all_rows = rows(page)
    for region in ruled_regions(page):
        # Rows inside the ruled box, plus a header row sitting on a filled rectangle at its top edge.
        inside = [r for r in all_rows if _within(r, region["bbox"]) and len(r) >= 2]
        if len(inside) >= 2:
            tables.append({"signal": "ruled", "bbox": region["bbox"], "rows": len(inside), "columns": columns(inside)})
    return tables


def detect_aligned(page: dict) -> list[dict]:
    """Runs of consecutive rows with at least three spans each that share column anchors."""
    tables = []
    run: list[list[dict]] = []

    def flush() -> None:
        if len(run) >= 3:
            found = columns(run)
            if len(found) >= 3:
                xs = [s["bbox"][0] for r in run for s in r] + [s["bbox"][2] for r in run for s in r]
                tables.append(
                    {
                        "signal": "aligned",
                        "bbox": [min(xs), run[0][0]["bbox"][1], max(xs), run[-1][0]["bbox"][3]],
                        "rows": len(run),
                        "columns": found,
                    }
                )
        run.clear()

    for row in rows(page):
        if len(row) >= MIN_ROW_SPANS and (not run or row[0]["origin"][1] - run[-1][0]["origin"][1] <= 40):
            run.append(row)
        else:
            flush()
            if len(row) >= MIN_ROW_SPANS:
                run.append(row)
    flush()
    return tables


def header_text(page: dict, table: dict) -> str:
    """The text of the table's first row, used to spot headers repeated on later pages."""
    for row in rows(page):
        if row[0]["bbox"][1] >= table["bbox"][1] - 1 and _within(row, table["bbox"]):
            return " ".join(s["text"] for s in row)
    return ""
