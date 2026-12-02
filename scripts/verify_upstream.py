"""Compare supported encoding fixtures from an offline, pinned upstream checkout."""

import collections
import json
from pathlib import Path
import subprocess
import sys

REVISION = "07796958fad5af04b9436acbf570a351a890607c"

# Cases whose expected output uses keyed tabular objects (upstream §9.5),
# which SPEC.md §2 does not enable. Listed by name so that negative keyed
# cases (objects that must stay in nested form) are still compared.
KEYED_FORM = {
    ("objects-keyed.json", "encodes objects of uniform objects in keyed tabular form"),
    ("objects-keyed.json", "encodes an eligible root object with a keyless keyed header"),
    ("objects-keyed.json", "collapses uniform nested object columns inside keyed headers"),
    ("objects-keyed.json", "orders fields by the first entry value's encounter order"),
    ("objects-keyed.json", "quotes entry keys per key encoding"),
    ("objects-keyed.json", "quotes entry-row cells containing the active delimiter"),
    ("objects-keyed.json", "emits a keyed header on the hyphen line when it is the first field of a list item"),
}
SUPPORTED_OPTIONS = {"delimiter", "indent", "indentSize"}
# Exact totals for the pinned revision; any drift fails.
EXPECTED_PASSED = 134
EXPECTED_SKIPPED = {"non-comma delimiter": 19, "keyed tabular form": 7}


def main():
    if len(sys.argv) not in (3, 4):
        raise SystemExit("Usage: python3 scripts/verify_upstream.py BINARY UPSTREAM_CHECKOUT [REVISION]")
    binary = str(Path(sys.argv[1]).resolve())
    upstream = Path(sys.argv[2])
    if len(sys.argv) == 4 and sys.argv[3] != REVISION:
        raise SystemExit(f"Requested revision {sys.argv[3]} differs from pinned {REVISION}")
    revision = subprocess.check_output(["git", "-C", str(upstream), "rev-parse", "HEAD"], text=True).strip()
    if revision != REVISION:
        raise SystemExit(f"Expected upstream revision {REVISION}, found {revision}")
    passed = 0
    skipped = collections.defaultdict(list)
    seen_keyed = set()
    fixtures = sorted((upstream / "tests/fixtures/encode").glob("*.json"))
    if not fixtures:
        raise SystemExit("No upstream encoder fixtures found")
    for path in fixtures:
        for case in json.loads(path.read_text(encoding="utf-8"))["tests"]:
            options = case.get("options", {})
            unknown = set(options) - SUPPORTED_OPTIONS
            if unknown:
                raise AssertionError((path.name, case["name"], "unsupported options", sorted(unknown)))
            expected = case["expected"]
            ident = (path.name, case["name"])
            if ident in KEYED_FORM:
                seen_keyed.add(ident)
            if options.get("delimiter", ",") != ",":
                skipped["non-comma delimiter"].append(ident)
                continue
            if ident in KEYED_FORM:
                skipped["keyed tabular form"].append(ident)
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
    if seen_keyed != KEYED_FORM:
        raise AssertionError(("keyed-form exclusions not found", sorted(KEYED_FORM - seen_keyed)))
    counts = {reason: len(cases) for reason, cases in skipped.items()}
    for reason, cases in sorted(skipped.items()):
        for file_name, case_name in cases:
            print(f"SKIP [{reason}] {file_name}: {case_name}")
    total_skipped = sum(counts.values())
    print(f"Pinned upstream encoder fixtures: {passed} passed; {total_skipped} skipped "
          f"({', '.join(f'{n} {r}' for r, n in sorted(counts.items()))})")
    if passed != EXPECTED_PASSED or counts != EXPECTED_SKIPPED:
        raise AssertionError(("fixture totals drifted", passed, counts))


if __name__ == "__main__":
    main()
