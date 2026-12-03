.PHONY: test test-api uds-test lab-test ocr-eval

test: test-api uds-test lab-test

# The Rust API layer (needs DATABASE_URL, see .env.example).
test-api:
	cargo test

# UDS schema, reference validator and conformance suite (needs: pip install -r packages/uds-schema/requirements-dev.txt).
uds-test:
	python3 -I -m pytest -q -p no:cacheprovider packages/uds-schema/tests

# Document Lab: extraction, tables, sandbox and OCR (needs pymupdf, pillow, pytest, jsonschema; OCR tests need tesseract).
lab-test:
	cd services/document-intelligence && python3 -I -m pytest -q -p no:cacheprovider

# Print the OCR evaluation table used in docs/PHASE1_FINDINGS.md.
ocr-eval:
	cd services/document-intelligence && PYTHONPATH=src python3 -W ignore -m udip_lab.cli ocr-eval
