"""Reference validator for UDS 1.0.

Stage 1 validates structure against schema/uds-1.0.schema.json.
Stage 2 checks the cross-reference rules S001-S010 that JSON Schema cannot express.

This module is the executable definition of the rules for the conformance suite. The production
validator (the Rust compiler) must produce the same verdicts for every case in
conformance/cases.json.
"""

from __future__ import annotations

import copy
import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Iterator

from jsonschema import Draft202012Validator, FormatChecker

PACKAGE_ROOT = Path(__file__).resolve().parent.parent
SCHEMA_PATH = PACKAGE_ROOT / "schema" / "uds-1.0.schema.json"

# Every semantic rule this validator can report. docs/UDS_SPECIFICATION.md must describe each one.
CODES = {
    "S001": "Element ids (and column ids within a table) must be unique.",
    "S002": "A field reference must resolve to a declared field in its scope.",
    "S003": "An image must reference a declared asset.",
    "S004": "A $token or styleRef must exist in the theme.",
    "S005": "A table must be bound to an array field.",
    "S006": "An i18n key must be defined for the default locale and every listed locale.",
    "S007": "sum must iterate over an array field.",
    "S008": "An image binding must reference an image field.",
    "S009": "Calculated fields must not depend on themselves.",
    "S010": "Field names must be unique within their scope.",
}

_ANY = object()  # row scope exists but its fields are unknown (avoids cascading errors)

_COLOR_KEYS = {"color", "background", "fill", "zebraColor"}


@dataclass(frozen=True)
class Issue:
    stage: str  # "schema" or "semantic"
    code: str  # "SCHEMA" or one of CODES
    path: str  # JSON pointer to the offending value
    message: str


def pointer(parts: Any) -> str:
    return "".join("/" + str(p).replace("~", "~0").replace("/", "~1") for p in parts)


def load_schema() -> dict:
    return json.loads(SCHEMA_PATH.read_text())


def _flatten(error) -> Iterator[Any]:
    yield error
    for child in error.context or ():
        yield from _flatten(child)


def validate_schema(doc: Any) -> list[Issue]:
    validator = Draft202012Validator(load_schema(), format_checker=FormatChecker())
    issues = []
    for top in validator.iter_errors(doc):
        for error in _flatten(top):
            issues.append(Issue("schema", "SCHEMA", pointer(error.absolute_path), error.message))
    return issues


def validate_semantics(doc: dict) -> list[Issue]:
    return _Semantics(doc).run()


def validate(doc: Any) -> list[Issue]:
    """Schema issues if the structure is invalid; otherwise semantic issues."""
    return validate_schema(doc) or validate_semantics(doc)


class _Semantics:
    def __init__(self, doc: dict) -> None:
        self.doc = doc
        self.issues: list[Issue] = []
        self.fields: dict[str, dict] = {}
        self.theme = doc.get("theme", {})
        self.assets = doc.get("assets", {})
        self.localization = doc.get("localization")
        self.element_ids: set[str] = set()

    def add(self, code: str, path: list, message: str) -> None:
        self.issues.append(Issue("semantic", code, pointer(path), message))

    def run(self) -> list[Issue]:
        self.check_fields()
        self.walk_tokens(self.doc["layout"], ["layout"])
        self.walk_tokens(self.theme.get("typography", {}), ["theme", "typography"])
        for index, block in enumerate(self.doc["layout"]["blocks"]):
            self.element(block, ["layout", "blocks", index], None)
        return self.issues

    # -- data schema --------------------------------------------------------------------------

    def check_fields(self) -> None:
        fields = self.doc.get("dataSchema", {}).get("fields", [])
        base = ["dataSchema", "fields"]

        for index, field in enumerate(fields):
            if field["name"] in self.fields:
                self.add("S010", base + [index, "name"], f"duplicate field '{field['name']}'")
            self.fields.setdefault(field["name"], field)

        for index, field in enumerate(fields):
            path = base + [index]
            if "calculated" in field:
                self.expression(field["calculated"], path + ["calculated"], None)
            if field["type"] == "array":
                self.check_item_fields(field, path)

        self.check_cycles(fields, base, scope="document")

    def check_item_fields(self, array: dict, path: list) -> None:
        items = array["itemFields"]
        seen: dict[str, dict] = {}
        for index, item in enumerate(items):
            if item["name"] in seen:
                self.add("S010", path + ["itemFields", index, "name"], f"duplicate item field '{item['name']}'")
            seen.setdefault(item["name"], item)
        for index, item in enumerate(items):
            if "calculated" in item:
                self.expression(item["calculated"], path + ["itemFields", index, "calculated"], seen)
        self.check_cycles(items, path + ["itemFields"], scope="row")

    def check_cycles(self, fields: list[dict], path: list, scope: str) -> None:
        calculated = {f["name"]: i for i, f in enumerate(fields) if "calculated" in f}
        deps = {
            name: {ref for ref, ref_scope in _references(fields[i]["calculated"]) if ref_scope == scope and ref in calculated}
            for name, i in calculated.items()
        }

        def reaches(start: str, target: str, seen: set[str]) -> bool:
            for nxt in deps[start]:
                if nxt == target or (nxt not in seen and reaches(nxt, target, seen | {nxt})):
                    return True
            return False

        for name, i in calculated.items():
            if reaches(name, name, {name}):
                self.add("S009", path + [i, "calculated"], f"'{name}' depends on itself")

    # -- references ---------------------------------------------------------------------------

    def resolve(self, name: str, scope: str, row: Any, path: list) -> dict | None:
        if scope == "row":
            if row is _ANY:
                return None
            if row is None:
                self.add("S002", path, f"row-scoped reference '{name}' outside a table or sum")
                return None
            field = row.get(name)
            if field is None:
                self.add("S002", path, f"'{name}' is not an item field of the enclosing array")
            return field
        field = self.fields.get(name)
        if field is None:
            self.add("S002", path, f"'{name}' is not a declared field")
        return field

    def expression(self, expr: dict, path: list, row: Any) -> None:
        op = expr["op"]
        if op == "field":
            self.resolve(expr["name"], expr.get("scope", "document"), row, path + ["name"])
        elif op == "literal":
            return
        elif op == "not":
            self.expression(expr["arg"], path + ["arg"], row)
        elif op == "sum":
            target = self.fields.get(expr["over"])
            if target is None:
                self.add("S002", path + ["over"], f"'{expr['over']}' is not a declared field")
                inner: Any = _ANY
            elif target["type"] != "array":
                self.add("S007", path + ["over"], f"'{expr['over']}' is not an array field")
                inner = _ANY
            else:
                inner = {f["name"]: f for f in target["itemFields"]}
            self.expression(expr["of"], path + ["of"], inner)
        else:
            for index, arg in enumerate(expr["args"]):
                self.expression(arg, path + ["args", index], row)

    def content(self, content: list[dict], path: list, row: Any) -> None:
        for index, value in enumerate(content):
            here = path + [index]
            kind = value["kind"]
            if kind == "binding":
                self.resolve(value["field"], value.get("scope", "document"), row, here + ["field"])
            elif kind == "expression":
                self.expression(value["expr"], here + ["expr"], row)
            elif kind == "i18n":
                self.translation(value["key"], here + ["key"])

    def translation(self, key: str, path: list) -> None:
        strings = (self.localization or {}).get("strings", {})
        default = (self.localization or {}).get("defaultLocale")
        if self.localization is None:
            self.add("S006", path, f"i18n key '{key}' used but the document has no localization")
            return
        for locale in {default, *strings}:
            if key not in strings.get(locale, {}):
                self.add("S006", path, f"i18n key '{key}' is not defined for locale '{locale}'")

    # -- layout -------------------------------------------------------------------------------

    def element(self, el: dict, path: list, row: Any) -> None:
        if el["id"] in self.element_ids:
            self.add("S001", path + ["id"], f"duplicate element id '{el['id']}'")
        self.element_ids.add(el["id"])

        if "visibleIf" in el:
            self.expression(el["visibleIf"], path + ["visibleIf"], row)

        kind = el["type"]
        if kind == "text":
            self.content(el["content"], path + ["content"], row)
        elif kind == "image":
            self.image(el, path, row)
        elif kind == "table":
            self.table(el, path, row)
        elif kind in ("group", "header", "footer"):
            for index, child in enumerate(el["children"]):
                self.element(child, path + ["children", index], row)

    def image(self, el: dict, path: list, row: Any) -> None:
        source = el["source"]
        here = path + ["source"]
        if source["kind"] == "asset":
            asset = self.assets.get(source["asset"])
            if asset is None:
                self.add("S003", here + ["asset"], f"unknown asset '{source['asset']}'")
            elif asset["kind"] != "image":
                self.add("S003", here + ["asset"], f"asset '{source['asset']}' is not an image")
            return
        field = self.resolve(source["field"], source.get("scope", "document"), row, here + ["field"])
        if field is not None and field["type"] != "image":
            self.add("S008", here + ["field"], f"'{source['field']}' is a {field['type']} field, not an image")

    def table(self, el: dict, path: list, row: Any) -> None:
        target = self.fields.get(el["dataBinding"])
        inner: Any = _ANY
        if target is None:
            self.add("S002", path + ["dataBinding"], f"'{el['dataBinding']}' is not a declared field")
        elif target["type"] != "array":
            self.add("S005", path + ["dataBinding"], f"'{el['dataBinding']}' is a {target['type']} field, not an array")
        else:
            inner = {f["name"]: f for f in target["itemFields"]}

        if "emptyState" in el:
            self.content(el["emptyState"], path + ["emptyState"], row)

        column_ids: set[str] = set()
        for index, column in enumerate(el["columns"]):
            here = path + ["columns", index]
            if column["id"] in column_ids:
                self.add("S001", here + ["id"], f"duplicate column id '{column['id']}'")
            column_ids.add(column["id"])
            self.content(column["header"], here + ["header"], row)
            self.content(column["cell"], here + ["cell"], inner)

    # -- theme tokens -------------------------------------------------------------------------

    def walk_tokens(self, node: Any, path: list) -> None:
        if isinstance(node, list):
            for index, item in enumerate(node):
                self.walk_tokens(item, path + [index])
        elif isinstance(node, dict):
            for key, value in node.items():
                here = path + [key]
                if isinstance(value, str):
                    self.check_token(key, value, here)
                else:
                    self.walk_tokens(value, here)

    def check_token(self, key: str, value: str, path: list) -> None:
        if key in _COLOR_KEYS and value.startswith("$"):
            if value[1:] not in self.theme.get("colors", {}):
                self.add("S004", path, f"unknown theme color '{value}'")
        elif key == "fontFamily" and value.startswith("$"):
            if value[1:] not in self.theme.get("fonts", {}):
                self.add("S004", path, f"unknown theme font '{value}'")
        elif key == "styleRef":
            if value not in self.theme.get("typography", {}):
                self.add("S004", path, f"unknown typography style '{value}'")


def _references(expr: dict) -> Iterator[tuple[str, str]]:
    """Yield (field name, scope) for every field an expression reads."""
    op = expr["op"]
    if op == "field":
        yield expr["name"], expr.get("scope", "document")
    elif op == "not":
        yield from _references(expr["arg"])
    elif op == "sum":
        yield expr["over"], "document"
        yield from (r for r in _references(expr["of"]) if r[1] == "document")
    elif op != "literal":
        for arg in expr["args"]:
            yield from _references(arg)


# -- JSON Patch (RFC 6902 subset: add, remove, replace) used by the conformance cases -------------


def apply_patch(doc: Any, operations: list[dict]) -> Any:
    result = copy.deepcopy(doc)
    for operation in operations:
        parts = [p.replace("~1", "/").replace("~0", "~") for p in operation["path"].split("/")[1:]]
        parent = result
        for part in parts[:-1]:
            parent = parent[int(part)] if isinstance(parent, list) else parent[part]
        key = parts[-1]
        op = operation["op"]
        if isinstance(parent, list):
            index = len(parent) if key == "-" else int(key)
            if op == "add":
                parent.insert(index, copy.deepcopy(operation["value"]))
            elif op == "replace":
                parent[index] = copy.deepcopy(operation["value"])
            elif op == "remove":
                del parent[index]
            else:
                raise ValueError(f"unsupported op {op}")
        else:
            if op in ("add", "replace"):
                if op == "replace" and key not in parent:
                    raise KeyError(operation["path"])
                parent[key] = copy.deepcopy(operation["value"])
            elif op == "remove":
                del parent[key]
            else:
                raise ValueError(f"unsupported op {op}")
    return result
