# uds-schema

The canonical Universal Document Schema (UDS) 1.0: JSON Schema, worked examples, a reference validator and a conformance suite. Specification: [docs/UDS_SPECIFICATION.md](../../docs/UDS_SPECIFICATION.md).

```
schema/uds-1.0.schema.json   structural rules (JSON Schema 2020-12)
examples/valid/              documents every validator must accept
reference/uds_reference.py   structural + semantic (S001-S010) reference validator
conformance/cases.json       minimal mutations of the examples with the expected verdict
tests/                       pytest harness
```

## Run

```sh
pip install -r requirements-dev.txt
make uds-test            # from the repository root
```

## Adding a rule or element

1. Change the schema and/or `reference/uds_reference.py`.
2. Add a case to `conformance/cases.json` showing the smallest document that breaks it (the suite fails if a semantic rule has no case).
3. Describe it in `docs/UDS_SPECIFICATION.md` (the suite fails if a semantic rule code is undocumented).
4. Breaking changes need a new schema major version, not an edit to `uds/1.0`.
