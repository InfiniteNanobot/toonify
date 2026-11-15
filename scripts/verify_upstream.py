"""Compare supported encoding fixtures from an offline, pinned upstream checkout."""

import json
from pathlib import Path
import re
import subprocess
import sys

REVISION = "07796958fad5af04b9436acbf570a351a890607c"


def main():
    if len(sys.argv) != 3:
        raise SystemExit("Usage: python3 scripts/verify_upstream.py BINARY UPSTREAM_CHECKOUT")
    binary = str(Path(sys.argv[1]).resolve())
    upstream = Path(sys.argv[2])
    revision = subprocess.check_output(["git", "-C", str(upstream), "rev-parse", "HEAD"], text=True).strip()
    if revision != REVISION:
        raise SystemExit(f"Expected upstream revision {REVISION}, found {revision}")
    passed = skipped = 0
    fixtures = sorted((upstream / "tests/fixtures/encode").glob("*.json"))
    if not fixtures:
        raise SystemExit("No upstream encoder fixtures found")
    for path in fixtures:
        for case in json.loads(path.read_text(encoding="utf-8"))["tests"]:
            options = case.get("options", {})
            expected = case["expected"]
            if path.name == "objects-keyed.json" or options.get("delimiter", ",") != "," or re.search(r"\[\d+:", expected):
                skipped += 1
                continue
            args = [binary]
            indent = options.get("indent", options.get("indentSize"))
            if indent is not None:
                args += ["--indent", str(indent)]
            payload = json.dumps(case["input"], ensure_ascii=True, separators=(",", ":")).encode()
            result = subprocess.run(args, input=payload, capture_output=True, timeout=10)
            if result.returncode or result.stdout != expected.encode() or result.stderr:
                raise AssertionError((path.name, case["name"], result, expected))
            passed += 1
    print(f"Pinned upstream encoder fixtures: {passed} passed; {skipped} skipped (keyed objects or non-comma delimiters)")


if __name__ == "__main__":
    main()
