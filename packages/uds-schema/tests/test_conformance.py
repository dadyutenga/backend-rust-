import json
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

import uds_reference as uds

ROOT = Path(__file__).resolve().parent.parent
EXAMPLES = sorted((ROOT / "examples" / "valid").glob("*.json"))
CASES = json.loads((ROOT / "conformance" / "cases.json").read_text())["cases"]
SPEC = ROOT.parent.parent / "docs" / "UDS_SPECIFICATION.md"


def load_example(name: str) -> dict:
    return json.loads((ROOT / "examples" / "valid" / f"{name}.json").read_text())


def within(path: str, expected: str) -> bool:
    return expected == "" or path == expected or path.startswith(expected + "/")


def test_schema_is_a_valid_json_schema():
    Draft202012Validator.check_schema(uds.load_schema())


@pytest.mark.parametrize("example", EXAMPLES, ids=lambda p: p.stem)
def test_valid_examples_pass_both_stages(example):
    assert uds.validate(json.loads(example.read_text())) == []


@pytest.mark.parametrize("case", CASES, ids=lambda c: c["name"])
def test_conformance_case(case):
    base = load_example(case["base"])
    doc = uds.apply_patch(base, case["patch"])
    assert doc != base, "a case must change its base document"

    issues = uds.validate(doc)
    expect = case["expect"]

    if expect.get("valid"):
        assert issues == []
        return

    assert issues, "the document should have been rejected"
    assert {i.stage for i in issues} == {expect["stage"]}, issues

    matching = [
        i
        for i in issues
        if within(i.path, expect["path"]) and (expect["stage"] == "schema" or i.code == expect["code"])
    ]
    assert matching, f"expected {expect}, got {issues}"


def test_every_semantic_rule_has_a_failing_case():
    covered = {c["expect"]["code"] for c in CASES if "code" in c["expect"]}
    assert covered == set(uds.CODES)


def test_every_semantic_rule_is_documented():
    text = SPEC.read_text()
    missing = [code for code in uds.CODES if code not in text]
    assert not missing, f"{SPEC.name} does not describe {missing}"


def test_semantic_stage_does_not_run_on_structurally_invalid_documents():
    doc = load_example("minimal")
    doc["layout"]["blocks"][0]["content"] = []
    assert {i.stage for i in uds.validate(doc)} == {"schema"}


def test_format_checking_is_active():
    # jsonschema silently skips `date-time` unless rfc3339-validator is installed.
    from jsonschema import FormatChecker

    assert not FormatChecker().conforms("not-a-date", "date-time"), "pip install rfc3339-validator"
