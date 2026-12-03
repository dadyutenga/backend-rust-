"""Run extraction in a throwaway process. Invoked by sandbox.py; prints one JSON document."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from udip_lab.errors import InputRejected  # noqa: E402
from udip_lab.extract import extract  # noqa: E402


def main() -> int:
    path = Path(sys.argv[1])
    try:
        result = extract(path.read_bytes(), filename=sys.argv[2] if len(sys.argv) > 2 else None)
        print(json.dumps(result))
        return 0
    except InputRejected as error:
        print(json.dumps({"error": error.code, "message": error.message}))
        return 3


if __name__ == "__main__":
    sys.exit(main())
