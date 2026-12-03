# ADR 0001: Build a modular monolith first

## Context
The platform has several distinct concerns (API, extraction, AI analysis, compilation) written in different languages. Splitting them into services early adds deployment, versioning and debugging cost before any of the product risk is retired.

## Decision
Keep one repository and the smallest number of deployable units. Python extraction and the Rust compiler are separate modules with narrow, versioned interfaces (normalized page model in, UDS out; UDS plus data in, PDF out), but are not separate network services until load, isolation or team boundaries require it. No new service, package or datastore is added without a written reason.

## Consequences
Faster iteration and simpler local development. Module boundaries must be enforced by interface and tests, because the network will not enforce them. Extraction of a service later is a deliberate, documented change.
