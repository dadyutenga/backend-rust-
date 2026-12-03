import json
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
SOURCES = ROOT / "fixtures" / "source-documents"
FACTS = ROOT / "fixtures" / "expected-extractions"
NAMES = sorted(p.name.removesuffix(".facts.json") for p in FACTS.glob("*.facts.json"))


def read(name: str) -> bytes:
    return (SOURCES / f"{name}.pdf").read_bytes()


def facts(name: str) -> dict:
    return json.loads((FACTS / f"{name}.facts.json").read_text())


@pytest.fixture(scope="session")
def models():
    from udip_lab.extract import extract

    return {name: extract(read(name), filename=f"{name}.pdf") for name in NAMES}
