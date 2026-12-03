# ADR 0003: UDS is the canonical document format

## Context
Templates pass through extraction, AI, editing, binding, validation and rendering. If any AI provider or renderer owned the representation, switching either would mean rewriting every stored template, and AI output could carry executable content into the renderer.

## Decision
Templates are stored and exchanged as UDS, defined by a versioned JSON Schema plus semantic rules, with a conformance suite. The AI produces UDS proposals only; the compiler turns UDS into renderer instructions. Objects are closed (unknown properties are errors) and expressions are a closed tree with no code execution.

## Consequences
Providers and renderers are replaceable. Every producer and consumer must validate. Schema evolution needs explicit migrations. The schema is stricter than a typical template format on purpose.
