# Architecture

## Logical view

```
                    USERS / DEVELOPERS
                           |
                           v
                +-----------------------+
                | Web UI / API clients  |
                +-----------+-----------+
                            |
                            v
                +-----------------------+
                | API layer             |   OAuth 2.0, gateway, admin, logs,
                | (Rust, this repo)     |   analytics, later: tenancy + jobs
                +-----------+-----------+
                            |
            +---------------+----------------+
            |                                |
            v                                v
  +---------------------+        +------------------------+
  | Analysis pipeline   |        | Document compiler      |
  | Python              |        | Rust                   |
  | extract, OCR, vision|        | validate, layout, PDF  |
  +----------+----------+        +-----------+------------+
             |                               |
             +---------------+---------------+
                             v
                    +------------------+
                    | UDS document     |
                    +------------------+
```

This is a logical view, not a requirement to deploy each box separately. Start as a modular monolith (ADR 0001).

## What already exists in this repository

The repository began as a Laravel-for-Rust backend and already provides the platform's **API layer**: user auth, an OAuth 2.0 authorization server, an authenticated API gateway with per-client rate limiting and request logging, an admin API (clients, tokens, logs, audit log) and database analytics. Document features plug into it instead of a second API service being built (ADR 0002).

| Concern | Where it lives today |
| --- | --- |
| API, auth, gateway, admin, analytics | `src/`, `database/migrations/`, `tests/` (Rust) |
| Canonical document format | `packages/uds-schema/` |
| Extraction and AI pipeline | `services/document-intelligence/` (Python, Phase 1+) |
| UDS validator / compiler | `services/document-compiler/` (Rust, Phase 2) |
| Internal lab UI | `apps/lab-web/` (Phase 1/2) |
| Documentation | `docs/` |

## Technology choices

| Area | Choice | Reason |
| --- | --- | --- |
| API / orchestration | Rust (existing backend) | Already built and tested; no second API stack to run. See ADR 0002. |
| Extraction and AI | Python | Document and model ecosystem. |
| UDS compiler | Rust | Strong types, deterministic transformation. |
| PDF layout | Typst | Programmatic typesetting. |
| PDF extraction | PyMuPDF | Text, spans, fonts, geometry and drawings. |
| OCR | PaddleOCR or Tesseract (evaluate) | Scanned input. |
| Image processing | OpenCV + Pillow | Render comparison. |
| Design storage (later) | MongoDB | Nested, evolving specs. |
| Transactional storage | PostgreSQL (already used) | Financial and relational integrity. |
| Object storage (later) | MinIO / S3-compatible | Uploads, previews, outputs. |
| Queue (later) | Redis-backed; NATS JetStream only if justified | Async analysis and rendering. |
| Frontend (later) | Next.js + TypeScript | Product and developer portal. |

**Qualifications.** Do not add MongoDB, object storage or a queue in Phase 1: the Document Lab uses local JSON files and the local filesystem. Add persistence when the product needs accounts, multi-tenancy, concurrent jobs and transactional records. Do not add a service or package without a written reason.

## Data flow

```
upload -> validate type/size -> quarantine -> sandboxed parse
      -> text/geometry extraction + page rendering
      -> normalized page model -> AI analysis -> UDS proposal
      -> schema + semantic validation -> render preview -> compare
      -> human review/approval -> immutable published template version
      -> generate: UDS version + validated data + assets -> compiler -> PDF
```

Rendering is deterministic: the compiler's only inputs are an immutable UDS version, validated input data, the renderer version and referenced assets.

## Storage boundaries (target)

- **Design data** (UDS documents, template versions): document store.
- **Transactional data** (generated documents, usage, billing): PostgreSQL.
- **Binary data** (uploads, page images, assets, outputs): object storage, by reference — never embedded in UDS.

Templates and financial records are never mixed in one table or API resource.

## Repository layout

```
apps/
  lab-web/                 internal laboratory UI (Phase 1/2)
services/
  document-intelligence/   Python extraction and AI pipeline
  document-compiler/       Rust UDS validator and compiler
packages/
  uds-schema/              canonical schema, examples, conformance suite
fixtures/                  licensed sample documents and expected outputs
infrastructure/            docker, local-dev, observability
docs/                      this documentation and ADRs
src/, database/, tests/    existing Rust API layer
```

`packages/api-contracts`, `packages/sdk-typescript` and `apps/web` are deferred until there is a public API to describe (see BUILD_ROADMAP.md).
