# ADR 0002: The existing Rust backend is the API layer

## Context
The specification suggests a Go API for authentication, tenancy and jobs. This repository already contains a Rust (Laravel-for-Rust) backend with user auth, an OAuth 2.0 server, an API gateway with scopes, per-client rate limiting and request logging, an admin API, audit logging and analytics — all tested.

## Decision
Document features (uploads, analysis jobs, templates, rendering) are added to this backend. Phase 1–3 need no separate API service. A Go API is not introduced unless a concrete problem the Rust backend cannot solve is identified.

## Consequences
One API stack to operate and secure, and reuse of the existing OAuth and gateway work. The Python pipeline and Rust compiler are called by the backend, not exposed directly. This departs from the specification's technology table and should be confirmed by the founder.
