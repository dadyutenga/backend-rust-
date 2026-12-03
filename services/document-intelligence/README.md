# document-intelligence

Python extraction and AI pipeline. **Phase 1 (Document Lab) is implemented; the AI analysis stage (Phase 3) is not.**

What exists (`src/udip_lab`):

| Module | Purpose |
| --- | --- |
| `intake.py` | Decide file type from content; size and page limits. |
| `extract.py` | PyMuPDF extraction into the normalized page model (`schemas/page-model-0.1.schema.json`); page rendering. |
| `tables.py` | Ruled and aligned-text table detection experiments. |
| `ocr.py`, `evaluation.py` | Tesseract wrapper and the OCR evaluation behind `docs/PHASE1_FINDINGS.md`. |
| `sandbox.py`, `worker.py` | Parse untrusted files in a resource-limited child process. |
| `overlay.py` | Draw spans, rules, images and detected tables over a rendered page. |
| `cli.py` | `udip-lab extract FILE --out DIR`, `udip-lab ocr-eval`. |

Results and the go/no-go note: [docs/PHASE1_FINDINGS.md](../../docs/PHASE1_FINDINGS.md). Rules: [docs/AI_PIPELINE.md](../../docs/AI_PIPELINE.md), [docs/SECURITY.md](../../docs/SECURITY.md).

## Run

```sh
pip install pymupdf pillow pytest jsonschema rfc3339-validator fonttools   # or: pip install -e '.[dev]'
make lab-test                                   # from the repository root
PYTHONPATH=src python3 -m udip_lab.cli extract ../../fixtures/source-documents/invoice-en-ruled.pdf --out /tmp/lab
```

Open `page-1.overlay.png` in the output directory to inspect what was extracted.

OCR tests and `ocr-eval` need Tesseract with English and Swahili data (`apt-get install tesseract-ocr tesseract-ocr-swa`); without it the OCR tests are skipped.

## Rules for this package

- The page model contains no PyMuPDF types, so the extractor can change without touching later stages.
- Never trust a file's name or declared type. Parse only inside the sandbox in any server context.
- Do not log document text or extracted values.
