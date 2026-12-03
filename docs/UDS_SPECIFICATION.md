# Universal Document Schema (UDS) 1.0

UDS is the platform's canonical, versioned representation of a reusable document template. It sits between extraction, AI analysis, editing, data binding, validation and rendering. AI providers and renderers do not own it, and nothing outside UDS is allowed to be the source of truth for a template.

- Machine-readable definition: [`packages/uds-schema/schema/uds-1.0.schema.json`](../packages/uds-schema/schema/uds-1.0.schema.json) (JSON Schema draft 2020-12).
- Worked examples: [`packages/uds-schema/examples/valid/`](../packages/uds-schema/examples/valid/).
- Executable rules and conformance suite: [`packages/uds-schema/`](../packages/uds-schema/README.md).

Where this document and the JSON Schema disagree, that is a bug; fix both in the same change.

## 1. Validation is two stages

1. **Structural** — the document must satisfy the JSON Schema. Every object is closed (`additionalProperties: false` or `unevaluatedProperties: false`), so unknown properties are errors, not extensions.
2. **Semantic** — cross-reference rules S001–S010 below, which JSON Schema cannot express. Semantic checks only run on structurally valid documents.

AI output is untrusted until it passes both stages. A validator must never partially accept a document.

## 2. Document shape

| Property | Required | Purpose |
| --- | --- | --- |
| `schema` | yes | Always `uds/1.0`. |
| `id` | yes | Template identifier, `^[a-z][a-z0-9_-]{2,63}$`. |
| `document` | yes | `type` (`INVOICE`, `QUOTATION`, `RECEIPT`, `DELIVERY_NOTE`, `CERTIFICATE`, `LETTER`, `FORM`, `OTHER`), `locale`, `name`. |
| `page` | yes | Size, orientation, **unit**, margins. |
| `layout` | yes | `mode` (`flow` or `positioned`) and the ordered `blocks`. |
| `theme` | no | Color, font and typography tokens. |
| `dataSchema` | no | Declared input fields, including repeating collections and calculated fields. |
| `assets` | no | Images and fonts by reference. |
| `localization` | no | Default locale and translation strings. |
| `variantOf` | no | Link to the template this one is a locale, brand or layout variant of. |
| `provenance` | no | Where the template came from, confidence and review status. |
| `compatibility` | no | Minimum compiler version, migration origin. |

A **template** (this document) is a design and a data contract. A **generated document** is a template version plus input data plus a render. They are different objects everywhere else in the platform.

## 3. Units and coordinates

`page.unit` (`pt` or `mm`) is the single length unit for the whole document. Every length — margins, sizes, gaps, borders, positioned boxes, `fontSize` excepted — is a plain non-negative number in that unit. `fontSize` is always points. There is no per-value unit, so units cannot be mixed by accident (see ADR 0004).

Positioned boxes use `{x, y, width, height, page}` measured from the **top-left of the page**, in `page.unit`. `page` is 1-based and defaults to 1. Standard sizes are `A3`, `A4`, `A5`, `Letter`, `Legal`; `custom` requires `page.width` and `page.height`, and standard sizes forbid them.

## 4. Layout modes

**Flow** — blocks follow document flow; `box` is forbidden. Suited to invoices, quotations, receipts. Elements may declare `size` (`width`/`height` as a length, `auto` or `fill`).

**Positioned** — every top-level block must carry a `box` and may only be `text`, `image`, `line`, `rectangle` or `table`. Suited to certificates, fixed forms and letterheads. Flow-only types (`group`, `spacer`, `pageBreak`, `header`, `footer`) are rejected.

Containers (`group`, `header`, `footer`) hold flow children only: a child may not have a `box` and may not itself be a `header` or `footer`.

## 5. Elements

Every element has a stable `id` (`^[a-z][a-z0-9_-]{0,63}$`) and a `type`, plus optional `role` (free semantic label such as `line-items` or `totals`), `style`, `styleRef`, `size`, `box`, `visibleIf` and `provenance`.

| `type` | Required | Notes |
| --- | --- | --- |
| `text` | `content` | Inline segments, see §7. |
| `image` | `source` | `{kind:"asset", asset}` or `{kind:"binding", field}`; optional `fit`, `alt`. |
| `line` | — | `direction`, `thickness`, `color`, `lineStyle`. |
| `rectangle` | — | `fill`, `stroke` (border), `radius`. |
| `table` | `dataBinding`, `columns` | Bound to an array field; per-column `header`, `cell`, `width`, `align`. |
| `group` | `children` | `direction` (`column`/`row`), `gap`. |
| `spacer` | `size` | Vertical or horizontal space in flow. |
| `pageBreak` | — | Forces a new page; combine with `visibleIf`. |
| `header` | `children` | Page header; `repeat`: `every-page`, `first-page`, `all-but-first`. |
| `footer` | `children` | Page footer; `repeat`: `every-page`, `last-page`, `all-but-last`. |

Styles are an allowlisted set of properties (font, weight, color, background, alignment, spacing, padding, border, radius, opacity). There is no free-form CSS and no escape hatch to renderer syntax. Colors are `#RRGGBB[AA]` or a `$token` from `theme.colors`; `fontFamily` may be a `$token` from `theme.fonts`; `styleRef` names a preset in `theme.typography`.

## 6. Data schema, bindings and calculated fields

`dataSchema.fields` declares what a caller may supply. Field `type` is one of `string`, `integer`, `decimal`, `boolean`, `date`, `datetime`, `image`, `array`. Names are dotted paths such as `invoice.number`; each declared name is a single flat key. An `array` field declares its `itemFields`, which are the only names visible in `row` scope inside a table or a `sum`.

A binding or expression refers to a field with a `scope`:

- `document` (default) — a top-level declared field.
- `row` — an item field of the array being iterated by the enclosing `table` or `sum`.

A field with `calculated` is computed, never supplied: it cannot be `required`, and it must be a scalar type. **Money arithmetic is performed by trusted compiler code using decimals, never by a language model and never with floating-point.**

## 7. Content and expressions

`text.content` and table `header`/`cell`/`emptyState` are lists of inline segments:

| `kind` | Meaning |
| --- | --- |
| `static` | Literal `text`. |
| `binding` | A field value with optional `format` and `fallback`. |
| `expression` | An expression result with optional `format`. |
| `i18n` | A translation `key`. |

Formats: `number` (`decimals`, `thousandsSeparator`), `currency` (ISO 4217 `currency`, `decimals`), `date` / `datetime` (`pattern`).

Expressions are a closed tree: `field`, `literal`, `add`, `sub`, `mul`, `div`, `eq`, `neq`, `gt`, `gte`, `lt`, `lte`, `and`, `or`, `not`, `concat`, and `sum` (`over` an array field, `of` an expression evaluated in row scope). There is no `eval`, no function call and no free-form code. An unknown `op` is a structural error.

## 8. Assets

`assets` maps an identifier to `{kind, uri, mediaType?, sha256?, widthPx?, heightPx?}`. A `uri` is `asset://…` (template-owned) or `org://…` (organization-level, such as a logo). Binary data is never embedded, and remote URLs are rejected so a template can never cause the renderer to fetch from the network.

## 9. Localization and variants

`localization.defaultLocale` plus `localization.strings[locale][key]` back `i18n` segments. `variantOf` records that a template is a `locale`, `brand` or `layout` variant of another template; it is a reference, not inheritance, so a variant remains independently renderable.

## 10. Provenance and review

`provenance` records `origin` (`import`, `ai`, `manual`, `migration`), the source file digest, the generator name and version, an overall `confidence`, and a `review` block with status `draft`, `proposed`, `approved` or `rejected`. `approved` and `rejected` require `reviewedBy` and `reviewedAt`. Elements may carry `provenance` (`extracted`, `inferred`, `manual`, confidence, source page and box).

Provenance is a record, not a gate: publication policy (for example, requiring approval before financial fields are published) is enforced by the platform, not by the schema.

## 11. Semantic rules

| Code | Rule |
| --- | --- |
| S001 | Element ids must be unique across the whole layout, including nested children. Column ids must be unique within their table. |
| S002 | Every field reference — binding, expression, `visibleIf`, table `dataBinding`, image binding — must resolve to a declared field in its scope. `row` scope is only valid inside a table's cells or a `sum`'s `of`. |
| S003 | An image `asset` source must name an entry of `assets` whose `kind` is `image`. |
| S004 | A `$token` color, `$token` font family or `styleRef` must exist in `theme.colors`, `theme.fonts` or `theme.typography`. |
| S005 | A table's `dataBinding` must be an `array` field. |
| S006 | An `i18n` key must be defined for the default locale and for every locale listed in `localization.strings`; using `i18n` without `localization` is an error. |
| S007 | `sum.over` must be an `array` field. |
| S008 | An image `binding` must reference an `image` field. |
| S009 | A calculated field must not depend, directly or transitively, on itself. |
| S010 | Field names must be unique among top-level fields, and item field names unique within an array. |

## 12. Versioning

- Every document carries `schema: "uds/<major>.<minor>"`.
- Published specs are immutable; a breaking change is a new major version with an explicit, tested migration (`compatibility.migratedFrom` records the origin).
- Published template versions are immutable. A new design is a new version.
- Fields are never silently reinterpreted. Old published documents must remain renderable by a compatible compiler, or be preserved together with their rendered output and render metadata.

## 13. Conformance

`packages/uds-schema/conformance/cases.json` holds minimal JSON-Patch mutations of the valid examples, each with the verdict (stage, rule code, offending path) that every validator must reach. The Python reference validator defines the rules today; the Rust compiler must reach the same verdicts for every case before it is trusted. Adding a rule means adding a code here, a case in `cases.json`, and the check in the reference validator — the test-suite enforces all three.
