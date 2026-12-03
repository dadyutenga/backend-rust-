# Build roadmap

> **Provenance of this plan.** The project specification supplied to start this work was truncated partway through section 6.3. It names Phases 1–3 and says each has explicit exit criteria, but the criteria themselves were not in the text received. The criteria below are **proposed** by the engineering team and must be replaced or confirmed against the full specification. Items marked *(proposed)* are not from the specification.

The phases run in order. Each phase ends when its exit criteria are met, not when time runs out.

## Phase 0 — Foundation (this change)

- Repository layout, documentation set and ADRs.
- **UDS 1.0** JSON Schema, valid examples, semantic rules S001–S010 and a conformance suite (`packages/uds-schema`).

Exit: `make uds-test` passes; docs describe every semantic rule; the Rust backend's tests are unaffected.

## Phase 1 — Document Lab and feasibility proof

**Status: implemented on synthetic fixtures; results in [PHASE1_FINDINGS.md](PHASE1_FINDINGS.md). Not yet proven on real documents.**

Goal: prove the hardest technical assumptions cheaply before building product. Local files and the local filesystem only — no new databases, queues or services.

Scope:
- Python extraction experiment on sample PDFs using PyMuPDF: page dimensions, text spans, fonts, bounds, colors, drawings and images, producing the normalized page model.
- Page rendering to PNG for visual comparison.
- OCR evaluation on scanned documents (PaddleOCR vs Tesseract).
- A fixture set of licensed sample documents (invoices, quotations, receipts, delivery notes) with expected extractions, including Swahili and mixed-language documents.
- An inspection tool for extraction against the source page (the `udip-lab extract` overlay images; a web UI was judged unnecessary for now).

Proposed exit criteria *(proposed)*:
- Normalized page model produced for the whole fixture set with no unhandled exceptions.
- Documented findings on what PyMuPDF can and cannot recover (fonts, colors, tables ruled by drawings versus whitespace) and on OCR accuracy for scans.
- A go/no-go note on whether reconstruction quality is plausible enough to proceed.

## Phase 2 — UDS compiler

Goal: a deterministic compiler from UDS plus data to PDF.

Scope:
- `services/document-compiler` (Rust): schema and semantic validation matching the conformance suite, layout resolution for flow and positioned layouts, Typst generation, PDF output.
- Decimal calculation engine for calculated fields and totals.
- Golden-document and visual-regression tests using hand-written UDS.

Proposed exit criteria *(proposed)*:
- Passes every case in `packages/uds-schema/conformance/cases.json`.
- Renders the example templates reproducibly (byte- or pixel-identical within documented limits for identical inputs and renderer version).
- Multi-page tables with repeated headers, headers/footers and Swahili/English text render correctly.
- Hostile inputs (huge tables, deep nesting, oversized strings) fail within resource limits.

## Phase 3 — AI reconstruction and visual refinement

Goal: turn an uploaded document into a UDS proposal that a human can approve.

Scope:
- Analysis stage: normalized page model + page images to a schema-constrained UDS proposal; bounded repair loop on validation failure.
- Render the proposal, compare with the source, iterate on visual differences.
- Separate visual and semantic scoring over the golden set.
- Human review and approval flow recorded in `provenance.review`.

Proposed exit criteria *(proposed)*:
- Reported visual and semantic scores over the golden set, with a written threshold for what is "good enough to offer to a customer".
- Every proposal passes structural and semantic validation or fails with explicit issues.
- No claim of pixel-perfect output in any customer material.

## Deferred until after Phase 3

Customer dashboard (`apps/web`), multi-tenant data model and permissions, billing, template marketplace, public API contracts and SDKs (`packages/api-contracts`, `packages/sdk-typescript`), MCP tools, MongoDB and object storage, queue infrastructure, DOCX/XLSX inputs, workflow automation.

## Commercial validation

Run alongside the engineering phases: put the Phase 1–2 output in front of real Tanzanian businesses and accountants, and confirm willingness to pay before widening scope.

## Open questions

1. **Full specification:** the text after section 6.3 (rest of extraction, later phases, exit criteria) has not been supplied.
2. **API stack:** the spec proposes Go for the API; this repository's existing Rust backend currently fills that role (ADR 0002). Confirm.
3. **Fonts:** which fonts are licensed for embedding in generated PDFs, and what is the fallback when a source font is unavailable?
4. **AI provider and data terms:** which provider, and what retention terms are acceptable for customer documents?
5. **Fixtures:** where do licensed, representative sample documents come from, and who owns them?
6. **Currency conventions:** TZS decimals (0 or 2) per customer, and how tax (VAT 18%) fields are modelled.
