"""Check upstream JSONTestSuite against the stricter toonify SPEC."""
import collections
import subprocess
import sys
from pathlib import Path

from verify_independent import oracle, invoke

# Independently pinned expectation; never derived from the checkout itself.
REVISION = "1ef36fa01286573e846ac449e8683f8833c5b26a"

# Explicit exceptions to upstream y_ classification; do not silently
# treat every disagreement as an implementation-defined case.
DUPLICATES = {
    "y_object_duplicated_key.json",
    "y_object_duplicated_key_and_value.json",
}

# Exact per-category totals for the pinned revision. A changed fixture set,
# a partial checkout, or a reclassification must fail instead of passing.
EXPECTED = {
    "SPEC duplicate exception": 2,
    "SPEC implementation-defined": 35,
    "upstream accept": 93,
    "upstream reject": 188,
}


def main():
    if len(sys.argv) != 4:
        raise SystemExit("Usage: python3 scripts/verify_jsonsuite.py BINARY SUITE_CHECKOUT REVISION")
    binary, suite, revision = sys.argv[1:]
    binary = str(Path(binary).resolve())
    suite = Path(suite)
    if revision != REVISION:
        raise SystemExit(f"Requested revision {revision} differs from pinned {REVISION}")
    actual = subprocess.check_output(
        ["git", "-C", str(suite), "rev-parse", "HEAD"], text=True
    ).strip()
    if actual != REVISION:
        raise SystemExit(f"Unpinned checkout: {actual}, expected {REVISION}")
    counts = collections.Counter()
    failures = []
    cases = sorted((suite / "test_parsing").glob("*.json"))
    if not cases:
        raise SystemExit("No JSONTestSuite fixtures")
    missing = DUPLICATES - {path.name for path in cases}
    if missing:
        raise SystemExit(f"Duplicate-key exceptions not found: {sorted(missing)}")
    for path in cases:
        data = path.read_bytes()
        category = path.name[:2]
        if path.name in DUPLICATES:
            expected = 2
            label = "SPEC duplicate exception"
        elif category == "y_":
            expected = 0
            label = "upstream accept"
        elif category == "n_":
            expected = 2
            label = "upstream reject"
        elif category == "i_":
            expected = oracle(data)
            label = "SPEC implementation-defined"
        else:
            failures.append((path.name, "unknown category"))
            continue
        try:
            result = invoke(binary, data)
            ok = result.returncode == expected and (
                (not result.stdout and bool(result.stderr)) if expected == 2
                else not result.stderr
            )
            if expected == 0:
                result.stdout.decode("utf-8")
            if not ok:
                failures.append((path.name, expected, result.returncode, repr(result.stderr[:200])))
            counts[(label, "pass" if ok else "fail")] += 1
        except (subprocess.TimeoutExpired, UnicodeError) as error:
            failures.append((path.name, str(error)))
            counts[(label, "fail")] += 1
    print(f"JSONTestSuite revision: {actual}; fixtures: {len(cases)}")
    for key, count in sorted(counts.items()):
        print(*key, count)
    totals = collections.Counter()
    for (label, _), count in counts.items():
        totals[label] += count
    if sum(totals.values()) != len(cases):
        failures.append(("<summary>", "classified cases do not cover every fixture"))
    if dict(totals) != EXPECTED:
        failures.append(("<summary>", f"category totals {dict(totals)} != {EXPECTED}"))
    for failure in failures:
        print("FAIL", failure)
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
