.PHONY: test test-api uds-test

test: test-api uds-test

# The Rust API layer (needs DATABASE_URL, see .env.example).
test-api:
	cargo test

# UDS schema, reference validator and conformance suite (needs: pip install -r packages/uds-schema/requirements-dev.txt).
uds-test:
	python3 -I -m pytest -q -p no:cacheprovider packages/uds-schema/tests
