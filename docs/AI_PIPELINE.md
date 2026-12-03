# AI and extraction pipeline

> **Status:** Sections 1–3 follow the project specification (inputs, ingestion stages, PDF extraction). The remainder of the specification was truncated when this baseline was written; sections 4–6 are the engineering contract implied by its principles and must be reconciled with the full text.

## 1. Supported inputs

Initial: PDF with selectable text, scanned PDF, PNG, JPEG. Later: DOCX, XLSX, TIFF, email attachments, multi-file packages. File type is determined from content, never from the extension or the MIME header alone.

## 2. Ingestion stages

```
UPLOAD -> FILE TYPE / SIZE VALIDATION -> QUARANTINE STORAGE -> SANDBOXED PARSING
   |-> TEXT / GEOMETRY EXTRACTION: text spans, fonts, bounds, drawings
   |-> PAGE RENDERING: page PNGs, page dimensions, image assets
   -> NORMALIZED PAGE MODEL -> AI ANALYSIS
```

## 3. PDF extraction

PyMuPDF is the first implementation. Extract where available: page dimensions; text blocks and spans; text content; bounding boxes; font names, sizes, flags and weights; text colors; drawing paths and shapes; embedded images. Output is a **normalized page model** — a stable, versioned JSON structure that does not leak PyMuPDF types — so the extractor can change without touching the analysis stage.

## 4. AI contract

- The model receives the normalized page model and page images and returns a **UDS proposal** as structured JSON constrained by the UDS JSON Schema. It never returns Typst, HTML, JavaScript or shell.
- The proposal is untrusted. It must pass structural and semantic validation (docs/UDS_SPECIFICATION.md §1) before anything else uses it.
- On validation failure, at most a small, fixed number of repair attempts may feed the validator's issues back to the model; after that the job fails with the issues attached. No silent acceptance.
- The model proposes field names, types and bindings. It does **not** compute financial values; totals are calculated fields evaluated by the compiler with decimals.
- Every proposal records provenance: generator name and version, per-element origin and confidence, and the source digest.
- The AI provider sits behind an interface so providers can be swapped without changing UDS.

## 5. Evaluation

Visual similarity and semantic correctness are scored separately and reported separately:

- **Visual:** render the proposal and compare with the source page images (structural and pixel metrics), per page and per region.
- **Semantic:** are the right fields identified, correctly typed, correctly bound, and do repeating regions map to tables?

A benchmark of golden documents (`fixtures/`, `tests/golden-documents/`) with expected extractions and expected UDS is the basis for any quality claim. No "pixel-perfect" claim without benchmark evidence.

## 6. Human review

A reconstructed template starts as `proposed`. Publishing requires an explicit approval recorded in `provenance.review` (reviewer and time). Review is mandatory for business identity, tax information, bank details and financial fields.

## 7. Failure and cost handling

Jobs are idempotent and carry an explicit state (queued, running, failed with reason, completed). Model calls have timeouts, bounded retries and a per-job cost ceiling. Uploaded documents may contain personal and financial data — see SECURITY.md before sending any document to a third-party provider.
