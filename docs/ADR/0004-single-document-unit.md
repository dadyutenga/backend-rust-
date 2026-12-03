# ADR 0004: One length unit per document

## Context
Extraction yields points, designers think in millimetres, and screens use pixels. Mixing units in one document is a classic source of silent layout errors.

## Decision
`page.unit` (`pt` or `mm`) is the only length unit in a UDS document. All lengths are plain numbers in that unit; font sizes are always points. Pixels never appear in UDS (image pixel dimensions are asset metadata only). Conversion happens at the edges: extractor to UDS, UDS to renderer.

## Consequences
Values are compact and unambiguous. Converting a template between units is a whole-document operation. A coordinate origin (top-left of the page) is fixed by the specification rather than chosen per element.
