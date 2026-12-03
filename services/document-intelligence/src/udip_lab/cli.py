"""Command-line entry point for the Document Lab.

    udip-lab extract FILE --out DIR [--dpi 144] [--no-sandbox]
    udip-lab ocr-eval
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from . import evaluation, ocr, overlay, tables
from .errors import InputRejected
from .extract import extract, render
from .sandbox import SandboxFailure, extract_sandboxed


def _extract(args: argparse.Namespace) -> int:
    source = Path(args.file)
    data = source.read_bytes()
    try:
        model = extract(data, filename=source.name) if args.no_sandbox else extract_sandboxed(data, filename=source.name)
        pngs = render(data, args.dpi)
    except InputRejected as error:
        print(f"rejected ({error.code}): {error.message}", file=sys.stderr)
        return 2
    except SandboxFailure as error:
        print(f"sandbox failure: {error}", file=sys.stderr)
        return 3

    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "page-model.json").write_text(json.dumps(model, indent=2))
    for page, png in zip(model["pages"], pngs):
        found = tables.detect_ruled(page) + tables.detect_aligned(page)
        (out / f"page-{page['number']}.png").write_bytes(png)
        (out / f"page-{page['number']}.overlay.png").write_bytes(overlay.draw(png, page, found, args.dpi))
        print(f"page {page['number']}: {page['kind']}, {len(page['blocks'])} blocks, {len(page['drawings'])} drawings, {len(found)} table signals")
    return 0


def _ocr_eval(_: argparse.Namespace) -> int:
    if not ocr.available():
        print("tesseract is not installed", file=sys.stderr)
        return 2
    print(evaluation.table(evaluation.evaluate()))
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="udip-lab")
    commands = parser.add_subparsers(dest="command", required=True)

    run = commands.add_parser("extract", help="extract a document into the normalized page model")
    run.add_argument("file")
    run.add_argument("--out", required=True)
    run.add_argument("--dpi", type=int, default=144)
    run.add_argument("--no-sandbox", action="store_true", help="parse in-process (debugging only)")
    run.set_defaults(handler=_extract)

    evaluate = commands.add_parser("ocr-eval", help="evaluate OCR on the synthetic fixtures")
    evaluate.set_defaults(handler=_ocr_eval)

    args = parser.parse_args(argv)
    return args.handler(args)


if __name__ == "__main__":
    sys.exit(main())
