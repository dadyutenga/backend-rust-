# Vision

## What we are building

A platform that understands existing business documents, reconstructs their structure and visual design as reusable templates, and generates new documents from structured data.

A business uploads an invoice, quotation, receipt or other document. The platform analyses it, identifies its content, layout, fields and style, rebuilds it as a template, lets the business review and approve it, and then generates new documents that keep the approved design.

It is **not** a one-off PDF generator. It is a document-intelligence system built on a deterministic document representation (UDS) and rendering pipeline.

> The AI analyses and proposes. The platform validates. A deterministic compiler renders. A human approves important results.

## Principles

1. **UDS is the platform's internal document language.** AI providers and renderers do not own the canonical representation.
2. **AI output is untrusted until validated.** Models return structured proposals, never executable code.
3. **Rendering is deterministic.** The same immutable UDS, input data, renderer version and assets reproduce the same result within documented limits.
4. **Visual similarity is not semantic correctness.** Both are evaluated.
5. **Humans approve before publication**, especially where business identity, tax, bank or financial fields are involved.
6. **Templates and financial records are separate concerns.**
7. **Published template versions are immutable.**
8. **Tenant isolation is mandatory** from the first multi-user release.
9. **Modular monolith first**; no microservices without a demonstrated need.
10. **Validate willingness to pay** before widening the platform.

## Users and jobs

- **Small and medium businesses** — recreate existing invoices and quotations, keep a consistent identity, produce English and Swahili variants, generate documents from customer and transaction data.
- **Accountants and accounting firms** — standardize documents across clients, reuse approved templates, extract data from supplier invoices and receipts.
- **Developers and SaaS companies** — generate branded PDFs by API, reconstruct customer-specific templates, receive webhooks when long-running analysis or rendering finishes.
- **Enterprise operations teams** — process large volumes, enforce approval and audit policy, integrate with ERP systems, preserve historical document integrity.

**Initial ideal customer:** a business that already issues invoices, quotations, receipts or delivery notes; has a design it wants to keep; generates documents often; relies on Word, Excel, manual PDF editing or custom developer work today; and can buy without a long procurement process. Sell the outcome — preserving a document design and generating professional documents reliably — not "AI".

**Initial promise:** *Upload your document. Recreate its template. Generate new documents using your own design.* Do not claim "pixel-perfect" until benchmark results support it.

**Initial validation market:** Tanzania. The ambition is global document-intelligence infrastructure.

## Non-goals for Phases 1–3

Full multi-tenant SaaS dashboard; subscription billing; public template marketplace; a full accounting or invoicing application; CRM; e-signature; a general workflow builder; autonomous financial agents; complex roles and permissions; multiple rendering engines; self-hosted large vision models; a fleet of microservices; mobile apps.

The first three phases produce a reliable technical engine, not a sprawling product.

## Two different outputs

A **reconstructed template** is a reusable design and data contract. A **generated business document** is a specific output populated with validated data. They are never the same object in the database or the API.

## Later platform capabilities (not Phase 1–3)

Data extraction, document comparison and validation, document-to-form conversion, document-to-workflow automation, developer APIs and SDKs, MCP tools for AI agents, template distribution and marketplace, enterprise processing.
