#!/usr/bin/env python3
"""Generate the synthetic Document Lab fixtures.

Everything here is invented: company names, customers, items and amounts are fictional, so the
fixtures carry no personal or financial data and no third-party licensing. The PDFs are committed;
rerun this script only to change them (output is not byte-reproducible because PDFs embed ids).

    python3 scripts/generate_fixtures.py

Writes fixtures/source-documents/*.pdf and fixtures/expected-extractions/*.facts.json. A facts file
states what is true about a fixture by construction (strings, page size, fonts, table shape), and is
what the tests check extraction against.
"""

from __future__ import annotations

import io
import json
import random
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path

import pymupdf
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SOURCES = ROOT / "fixtures" / "source-documents"
FACTS = ROOT / "fixtures" / "expected-extractions"
DEJAVU = Path("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
DEJAVU_BOLD = Path("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf")

A4 = (595, 842)


def rgb(hex_color: str) -> tuple[float, float, float]:
    return tuple(int(hex_color[i : i + 2], 16) / 255 for i in (1, 3, 5))


def money(value: Decimal) -> str:
    return f"{value.quantize(Decimal('0.01'), ROUND_HALF_UP):,.2f}"


class Face:
    """A font usable for drawing and measuring, either built in or embedded from a file."""

    def __init__(self, name: str, file: Path | None = None) -> None:
        self.name, self.file = name, file
        self.font = pymupdf.Font(fontfile=str(file)) if file else None

    def width(self, text: str, size: float) -> float:
        if self.font:
            return self.font.text_length(text, fontsize=size)
        return pymupdf.get_text_length(text, fontname=self.name, fontsize=size)


class Canvas:
    def __init__(self, doc: pymupdf.Document, size: tuple[int, int]) -> None:
        self.doc, self.size, self.page = doc, size, None
        self.faces: list[Face] = []
        self.new_page()

    def new_page(self) -> None:
        self.page = self.doc.new_page(width=self.size[0], height=self.size[1])
        for face in self.faces:
            if face.file:
                self.page.insert_font(fontname=face.name, fontfile=str(face.file))

    def use(self, face: Face) -> Face:
        self.faces.append(face)
        if face.file:
            self.page.insert_font(fontname=face.name, fontfile=str(face.file))
        return face

    def text(self, x: float, y: float, s: str, face: Face, size: float, color: str = "#202020", align: str = "left") -> None:
        width = face.width(s, size)
        x = {"left": x, "right": x - width, "center": x - width / 2}[align]
        self.page.insert_text((x, y), s, fontname=face.name, fontsize=size, color=rgb(color))

    def rect(self, x0: float, y0: float, x1: float, y1: float, fill: str | None = None, stroke: str | None = None, width: float = 0.5) -> None:
        self.page.draw_rect(pymupdf.Rect(x0, y0, x1, y1), color=rgb(stroke) if stroke else None, fill=rgb(fill) if fill else None, width=width)

    def line(self, x0: float, y0: float, x1: float, y1: float, color: str = "#BBBBBB", width: float = 0.5, dashes: str | None = None) -> None:
        self.page.draw_line((x0, y0), (x1, y1), color=rgb(color), width=width, dashes=dashes)


ITEMS_EN = [
    ("Portland cement 50kg bag", Decimal("40"), Decimal("17500")),
    ("Steel reinforcement bar 12mm", Decimal("120"), Decimal("8200")),
    ("River sand (per tonne)", Decimal("6"), Decimal("45000")),
    ("Roofing sheet 3m", Decimal("85"), Decimal("21500")),
    ("Delivery - Dar es Salaam", Decimal("1"), Decimal("250000")),
]
ITEMS_SW = [
    ("Saruji mfuko wa kilo 50", Decimal("40"), Decimal("17500")),
    ("Nondo ya milimita 12", Decimal("120"), Decimal("8200")),
    ("Mchanga wa mtoni (tani)", Decimal("6"), Decimal("45000")),
    ("Bati la mita 3", Decimal("85"), Decimal("21500")),
    ("Usafirishaji - Dar es Salaam", Decimal("1"), Decimal("250000")),
]


def totals(items: list[tuple[str, Decimal, Decimal]]) -> tuple[Decimal, Decimal, Decimal]:
    subtotal = sum((q * p for _, q, p in items), Decimal(0))
    vat = (subtotal * Decimal("0.18")).quantize(Decimal("0.01"), ROUND_HALF_UP)
    return subtotal, vat, subtotal + vat


def invoice(path: Path, *, labels: dict[str, str], items, accent: str, face_name: str, embedded: bool, grid: bool, number: str) -> dict:
    """A single-page flow invoice. `grid` draws a full cell grid; otherwise only row separators."""
    doc = pymupdf.open()
    c = Canvas(doc, A4)
    regular = c.use(Face("dejavu", DEJAVU) if embedded else Face(face_name))
    bold = c.use(Face("dejavub", DEJAVU_BOLD) if embedded else Face("hebo"))

    c.rect(0, 0, 595, 14, fill=accent)
    c.text(40, 60, "Mwanga Traders Ltd", bold, 20, accent)
    c.text(40, 76, "Plot 14, Nyerere Road, Dar es Salaam", regular, 8.5, "#777777")
    c.text(555, 60, labels["title"], bold, 16, "#202020", "right")
    c.text(555, 78, f"{labels['number']}: {number}", regular, 10, "#202020", "right")
    c.text(555, 92, f"{labels['date']}: 03 Dec 2026", regular, 10, "#202020", "right")

    c.text(40, 130, labels["bill_to"], bold, 8, "#777777")
    c.text(40, 145, "Kilimo Bora Cooperative", regular, 11)
    c.text(40, 159, "P.O. Box 220, Morogoro", regular, 9, "#555555")

    left, right, top = 40, 555, 200
    cols = {"desc": 46, "qty": 360, "price": 450, "amount": 551}
    c.rect(left, top, right, top + 22, fill=accent, stroke=accent if grid else None)
    for key, align in (("desc", "left"), ("qty", "right"), ("price", "right"), ("amount", "right")):
        c.text(cols[key], top + 15, labels[key], bold, 9.5, "#FFFFFF", align)

    y = top + 22
    for description, qty, price in items:
        c.text(cols["desc"], y + 15, description, regular, 10)
        c.text(cols["qty"], y + 15, f"{qty:,.0f}", regular, 10, align="right")
        c.text(cols["price"], y + 15, money(price), regular, 10, align="right")
        c.text(cols["amount"], y + 15, money(qty * price), regular, 10, align="right")
        y += 24
        c.line(left, y, right, y, "#DDDDDD", 0.4)
    if grid:
        for x in (left, 335, 375, 465, right):
            c.line(x, top, x, y, "#999999", 0.5)

    subtotal, vat, total = totals(items)
    for label, value, strong in ((labels["subtotal"], subtotal, False), (labels["vat"], vat, False), (labels["total"], total, True)):
        y += 20
        c.text(450, y, label, bold if strong else regular, 11 if strong else 10, accent if strong else "#202020", "right")
        c.text(551, y, money(value), bold if strong else regular, 11 if strong else 10, accent if strong else "#202020", "right")

    c.line(40, 790, 555, 790, "#DDDDDD", 0.5)
    c.text(40, 806, labels["thanks"], regular, 8.5, "#777777")
    save(doc, path)
    return {
        "pages": 1,
        "page_size": list(A4),
        "strings": ["Mwanga Traders Ltd", labels["title"], number, "Kilimo Bora Cooperative", money(total), money(vat), items[0][0]],
        "total": money(total),
        "accent": accent.lower(),
        "title_font_contains": "Bold",
        "table": {"style": "grid" if grid else "ruled", "rows": len(items), "columns": 4},
        "embedded_fonts": embedded,
    }


def quotation_borderless(path: Path) -> dict:
    """A table with no rules at all: columns exist only as aligned text."""
    doc = pymupdf.open()
    c = Canvas(doc, A4)
    regular, bold = c.use(Face("helv")), c.use(Face("hebo"))
    c.text(40, 60, "QUOTATION", bold, 22, "#333333")
    c.text(40, 80, "Quote no: Q-2026-0457    Valid until: 17 Dec 2026", regular, 10, "#555555")
    c.text(40, 120, "Prepared for: Kilimo Bora Cooperative", regular, 11)
    top = 170
    anchors = {"item": 40, "qty": 330, "price": 430, "amount": 555}
    for key, label in (("item", "Item"), ("qty", "Qty"), ("price", "Unit price"), ("amount", "Amount")):
        c.text(anchors[key], top, label, bold, 10, "#333333", "left" if key == "item" else "right")
    y = top
    for description, qty, price in ITEMS_EN:
        y += 22
        c.text(anchors["item"], y, description, regular, 10)
        c.text(anchors["qty"], y, f"{qty:,.0f}", regular, 10, align="right")
        c.text(anchors["price"], y, money(price), regular, 10, align="right")
        c.text(anchors["amount"], y, money(qty * price), regular, 10, align="right")
    _, _, total = totals(ITEMS_EN)
    c.text(555, y + 40, f"Total incl. VAT: {money(total)}", bold, 11, "#333333", "right")
    save(doc, path)
    return {
        "pages": 1,
        "page_size": list(A4),
        "strings": ["QUOTATION", "Q-2026-0457", ITEMS_EN[0][0], money(total)],
        "total": money(total),
        "table": {"style": "borderless", "rows": len(ITEMS_EN), "columns": 4},
        "embedded_fonts": False,
    }


def receipt_narrow(path: Path) -> dict:
    """An 80mm thermal-style receipt: tiny page, monospace, dashed separators."""
    size = (226, 520)
    doc = pymupdf.open()
    c = Canvas(doc, size)
    mono, mono_bold = c.use(Face("cour")), c.use(Face("cobo"))
    c.text(113, 30, "MWANGA TRADERS", mono_bold, 12, align="center")
    c.text(113, 44, "Dar es Salaam", mono, 8, align="center")
    c.line(10, 54, 216, 54, "#000000", 0.6, dashes="[3 2] 0")
    y = 70
    lines = [("Cement 50kg x2", "35,000.00"), ("Nails 4in x1", "4,500.00"), ("Paint 5L x1", "28,000.00")]
    for label, amount in lines:
        c.text(10, y, label, mono, 8.5)
        c.text(216, y, amount, mono, 8.5, align="right")
        y += 14
    c.line(10, y, 216, y, "#000000", 0.6, dashes="[3 2] 0")
    c.text(10, y + 16, "TOTAL", mono_bold, 10)
    c.text(216, y + 16, "67,500.00", mono_bold, 10, align="right")
    c.text(113, y + 44, "Asante - Karibu tena", mono, 8, align="center")
    save(doc, path)
    return {
        "pages": 1,
        "page_size": list(size),
        "strings": ["MWANGA TRADERS", "TOTAL", "67,500.00", "Asante - Karibu tena"],
        "total": "67,500.00",
        "table": {"style": "none", "rows": 0, "columns": 0},
        "embedded_fonts": False,
        "monospace": True,
    }


def invoice_multipage(path: Path) -> dict:
    """A long invoice whose table continues across pages with a repeated header and page numbers."""
    doc = pymupdf.open()
    c = Canvas(doc, A4)
    regular, bold = c.use(Face("helv")), c.use(Face("hebo"))
    accent = "#1F4E79"
    items = [(f"Line item {n:03d} - spare part", Decimal(1 + n % 5), Decimal(1000 + 125 * n)) for n in range(1, 61)]
    rows_per_page, header_h, row_h, first_top, later_top = 24, 22, 24, 160, 60

    def header(top: float) -> None:
        c.rect(40, top, 555, top + header_h, fill=accent)
        for x, label, align in ((46, "Description", "left"), (360, "Qty", "right"), (450, "Unit price", "right"), (551, "Amount", "right")):
            c.text(x, top + 15, label, bold, 9.5, "#FFFFFF", align)

    c.text(40, 60, "Mwanga Traders Ltd", bold, 20, accent)
    c.text(555, 60, "INVOICE", bold, 16, align="right")
    c.text(555, 78, "Invoice no: INV-2026-0902", regular, 10, align="right")
    top, index, pages = first_top, 0, 3
    for page_no in range(pages):
        if page_no:
            c.new_page()
            top = later_top
        header(top)
        y = top + header_h
        for description, qty, price in items[index : index + rows_per_page]:
            c.text(46, y + 15, description, regular, 9.5)
            c.text(360, y + 15, f"{qty:,.0f}", regular, 9.5, align="right")
            c.text(450, y + 15, money(price), regular, 9.5, align="right")
            c.text(551, y + 15, money(qty * price), regular, 9.5, align="right")
            y += row_h
            c.line(40, y, 555, y, "#DDDDDD", 0.4)
        index += rows_per_page
        c.text(297, 820, f"Page {page_no + 1} of {pages}", regular, 8.5, "#777777", "center")
    subtotal, vat, total = totals(items)
    last = doc[pages - 1]
    last.insert_text((450 - pymupdf.get_text_length("Total:", "hebo", 11), 700), "Total:", fontname="hebo", fontsize=11, color=rgb(accent))
    last.insert_text((551 - pymupdf.get_text_length(money(total), "hebo", 11), 700), money(total), fontname="hebo", fontsize=11, color=rgb(accent))
    save(doc, path)
    return {
        "pages": pages,
        "page_size": list(A4),
        "strings": ["INV-2026-0902", "Line item 001 - spare part", "Line item 060 - spare part", "Page 3 of 3", money(total)],
        "total": money(total),
        "table": {"style": "ruled", "rows": len(items), "columns": 4, "repeated_header": True},
        "embedded_fonts": False,
    }


def delivery_note_scan(path: Path) -> dict:
    """An image-only PDF: a delivery note rasterised at 150 dpi, then skewed, blurred and noised like a scan."""
    src = pymupdf.open()
    c = Canvas(src, A4)
    regular, bold = c.use(Face("helv")), c.use(Face("hebo"))
    c.text(40, 60, "DELIVERY NOTE", bold, 20)
    c.text(40, 84, "Delivery no: DN-2026-0318", regular, 11)
    c.text(40, 102, "Date: 03 December 2026", regular, 11)
    c.text(40, 140, "Deliver to: Kilimo Bora Cooperative, Morogoro", regular, 11)
    y = 190
    rows = [("Portland cement 50kg bag", "40"), ("Steel reinforcement bar 12mm", "120"), ("Roofing sheet 3m", "85")]
    c.text(40, y, "Description", bold, 11)
    c.text(520, y, "Qty", bold, 11, align="right")
    for description, qty in rows:
        y += 24
        c.text(40, y, description, regular, 11)
        c.text(520, y, qty, regular, 11, align="right")
    c.text(40, y + 80, "Received by: ____________________   Signature: ____________", regular, 11)
    pix = src[0].get_pixmap(dpi=150, alpha=False)
    image = Image.open(io.BytesIO(pix.tobytes("png"))).convert("L")
    rng = random.Random(7)
    image = image.rotate(0.6, resample=Image.BICUBIC, fillcolor=255).filter(ImageFilter.GaussianBlur(0.6))
    noisy = image.load()
    for _ in range(image.width * image.height // 40):
        x, y2 = rng.randrange(image.width), rng.randrange(image.height)
        noisy[x, y2] = max(0, min(255, noisy[x, y2] + rng.randint(-60, 60)))
    jpeg = io.BytesIO()
    image.save(jpeg, "JPEG", quality=70)
    doc = pymupdf.open()
    page = doc.new_page(width=A4[0], height=A4[1])
    page.insert_image(page.rect, stream=jpeg.getvalue())
    save(doc, path)
    return {
        "pages": 1,
        "page_size": list(A4),
        "strings": ["DELIVERY NOTE", "DN-2026-0318", "Kilimo Bora Cooperative", "Portland cement 50kg bag", "Roofing sheet 3m"],
        "scanned": True,
        "table": {"style": "none", "rows": 0, "columns": 0},
        "embedded_fonts": False,
    }


def save(doc: pymupdf.Document, path: Path) -> None:
    doc.set_metadata({"title": path.stem, "producer": "udip-fixture-generator"})
    try:
        doc.subset_fonts()  # keeps embedded-font fixtures small; needs fonttools
    except Exception:
        pass
    doc.save(path, garbage=4, deflate=True)
    doc.close()


def main() -> None:
    SOURCES.mkdir(parents=True, exist_ok=True)
    FACTS.mkdir(parents=True, exist_ok=True)
    en = {"title": "INVOICE", "number": "Invoice no", "date": "Date", "bill_to": "BILL TO", "desc": "Description", "qty": "Qty", "price": "Unit price", "amount": "Amount", "subtotal": "Subtotal", "vat": "VAT (18%)", "total": "Total", "thanks": "Thank you for your business"}
    sw = {"title": "ANKARA", "number": "Namba ya ankara", "date": "Tarehe", "bill_to": "MTEJA", "desc": "Maelezo", "qty": "Idadi", "price": "Bei ya kitengo", "amount": "Kiasi", "subtotal": "Jumla ndogo", "vat": "VAT (18%)", "total": "Jumla kuu", "thanks": "Asante kwa biashara yako"}
    builders = {
        "invoice-en-ruled": lambda p: invoice(p, labels=en, items=ITEMS_EN, accent="#087A52", face_name="helv", embedded=False, grid=False, number="INV-2026-0145"),
        "invoice-sw-grid": lambda p: invoice(p, labels=sw, items=ITEMS_SW, accent="#1F4E79", face_name="helv", embedded=True, grid=True, number="ANK-2026-0231"),
        "quotation-borderless": quotation_borderless,
        "receipt-narrow": receipt_narrow,
        "invoice-multipage": invoice_multipage,
        "delivery-note-scan": delivery_note_scan,
    }
    for name, build in builders.items():
        facts = build(SOURCES / f"{name}.pdf")
        facts["file"] = f"{name}.pdf"
        (FACTS / f"{name}.facts.json").write_text(json.dumps(facts, indent=2, ensure_ascii=False) + "\n")
        print("wrote", name)


if __name__ == "__main__":
    main()
