"""Check upstream JSONTestSuite against the stricter toonify SPEC."""
import collections
import json
import subprocess
import sys
from pathlib import Path

from verify_independent import oracle, invoke

# Explicit exceptions to upstream y_ classification; do not silently
# treat every disagreement as an implementation-defined case.
DUPLICATES = {
    "y_object_duplicated_key.json",
    "y_object_duplicated_key_and_value.json",
}


def main():
    binary, suite, revision = sys.argv[1:]
    binary = str(Path(binary).resolve())
    suite = Path(suite)
    actual = subprocess.check_output(
        ["git", "-C", str(suite), "rev-parse", "HEAD"], text=True
    ).strip()
    if actual != revision or len(revision) != 40:
        raise SystemExit(f"Unpinned checkout: {actual}, expected {revision}")
    counts = collections.Counter()
    failures = []
    cases = sorted((suite / "test_parsing").glob("*.json"))
    if not cases:
        raise SystemExit("No JSONTestSuite fixtures")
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
    for failure in failures:
        print("FAIL", failure)
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
