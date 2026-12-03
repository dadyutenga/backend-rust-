# Security

Documents are untrusted input that often contain personal and financial data. These rules apply from the first line of document-handling code.

## Uploads

- Validate size and the **actual file content** (magic bytes and a successful parse in the sandbox), not the extension or declared MIME type.
- Store every upload in quarantine until validation passes; never serve a quarantined file.
- Parse in a sandbox with resource limits (CPU, memory, wall clock, no network, read-only inputs). A malformed or hostile PDF must not be able to hang or compromise a worker.
- Page rendering and OCR run under the same limits.

## AI output

- Model output is data, never code. UDS has no scripting surface: expressions are a closed tree with no `eval`; styles are an allowlist; there is no free-form CSS, HTML or Typst in UDS.
- Validate structurally and semantically before use. Reject, never repair silently.
- Prompt injection: text extracted from a document is untrusted and can contain instructions. The model's output is constrained to the UDS schema and validated; it has no tools and no network access in the analysis stage.

## Rendering

- The compiler resolves assets only from `asset://` and `org://` references the platform owns. UDS rejects remote URLs, so a template cannot trigger outbound fetches (SSRF) or read local files.
- The compiler never evaluates data values as markup; all data is escaped for the target renderer.
- Rendering is deterministic and reproducible; keep the renderer version with every output.

## Tenancy and access

- Tenant isolation is mandatory from the first multi-user release: every template, upload, asset and generated document is scoped to a tenant and checked on every read and write.
- API access uses the existing OAuth 2.0 server and gateway (scopes, per-client rate limits, request and audit logs). Document endpoints define their own scopes, for example `documents:read`, `documents:write`, `templates:publish`.
- Published template versions are immutable; changes create a new version and are audit-logged.

## Data handling

- Do not log document content or extracted field values. Log identifiers, sizes, timings and outcomes.
- Encrypt stored documents at rest and all traffic in transit. Keep secrets out of the repository and out of logs.
- Retention is explicit and configurable; deletion removes originals, derived images and extracted data.
- Before a document is sent to a third-party AI provider, the provider's data-use and retention terms must be reviewed and the customer informed. Provide a path to a provider with zero retention, and later to private deployment for enterprise customers.

## Supply chain

Pin dependencies, review PDF/OCR/imaging libraries as high-risk (they parse hostile input), and keep them updated.
