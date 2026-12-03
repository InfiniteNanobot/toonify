"""Independent, deterministic black-box checks for the toonify CLI."""
import json
import random
import re
import subprocess
import sys
from pathlib import Path

SEED = 20261129


def reject_constant(value):
    raise ValueError(value)


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate decoded key")
        result[key] = value
    return result


def validate(value, depth=0):
    if isinstance(value, str):
        value.encode("utf-8")
    elif isinstance(value, (dict, list)):
        if depth >= 128:
            raise ValueError("depth limit")
        if isinstance(value, dict):
            for key, child in value.items():
                key.encode("utf-8")
                validate(child, depth + 1)
        else:
            for child in value:
                validate(child, depth + 1)


def oracle(payload):
    try:
        value = json.loads(
            payload.decode("utf-8"), object_pairs_hook=unique_object,
            parse_int=str, parse_float=str, parse_constant=reject_constant,
        )
        validate(value)
        return 0
    except (ValueError, RecursionError):
        return 2


def invoke(binary, payload, *args):
    return subprocess.run(
        [binary, *args], input=payload, capture_output=True, timeout=10,
    )


def check(binary, payload, expected, *args):
    result = invoke(binary, payload, *args)
    assert (result.returncode, result.stdout, result.stderr) == (
        0, expected.encode("utf-8"), b"",
    ), (payload, args, expected, result)


def encode(value):
    return json.dumps(value, ensure_ascii=True, separators=(",", ":")).encode()


def random_value(rng, depth=0):
    atoms = [None, True, False, 0, -17, 123, "", "null", "a,b",
             "é", "😀", "a\n\t", "a=b", "a.b", "\\", "01"]
    if depth >= 4 or rng.randrange(3) == 0:
        return rng.choice(atoms)
    if rng.randrange(2):
        return [random_value(rng, depth + 1) for _ in range(rng.randrange(5))]
    return {f"k{i}": random_value(rng, depth + 1) for i in range(rng.randrange(5))}


def parser_checks(binary):
    rng = random.Random(SEED)
    cases = [
        b"", b"null", b"true false", b"01", b"1e+", b"[1,]",
        b'{"a":0,"\\u0061":1}', b'"\\ud800"', b'"\\udc00"',
        b'"\\ud83d\\ude00"', b'"\\ud800\\u0041"', b'"\xff"',
        b'\xef\xbb\xbf{}', b'{"a":0,"a":1}', b'[NaN]', b'[Infinity]',
        b'"\x00"', b'"\\u0000"', b'{"":0}', b'{"a":1,"\\u0062":2}',
    ]
    for depth in (127, 128, 129):
        cases += [b"[" * depth + b"0" + b"]" * depth,
                  b'{"x":' * depth + b"0" + b"}" * depth]
    for _ in range(300):
        payload = encode(random_value(rng))
        cases.append(payload)
        pos = rng.randrange(len(payload))
        cases.append(payload[:pos] + payload[pos + 1:])
        pos = rng.randrange(len(payload) + 1)
        cases.append(payload[:pos] + bytes([rng.randrange(256)]) + payload[pos:])
        pos = rng.randrange(len(payload))
        cases.append(payload[:pos] + bytes([rng.randrange(256)]) + payload[pos + 1:])
    counts = {0: 0, 2: 0}
    for payload in cases:
        expected = oracle(payload)
        result = invoke(binary, payload)
        assert result.returncode == expected, (payload, expected, result)
        if expected == 2:
            assert not result.stdout and result.stderr, (payload, result)
        else:
            assert not result.stderr, (payload, result)
            result.stdout.decode("utf-8")
        counts[expected] += 1
    print(f"JSON oracle: {counts[0]} accepted, {counts[2]} rejected; seed={SEED}")


def string_token(value):
    # Independent specification predicate and Python JSON escaping.
    numeric = re.fullmatch(r"[+-]?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?", value)
    quoted = (not value or value in ("true", "false", "null")
              or value[0] in " \t-#" or value[-1] in " \t"
              or numeric or any(ord(c) < 32 or c in ':"\\[]{},' for c in value))
    if not quoted:
        return value
    return '"' + "".join(
        f"\\u{ord(c):04x}" if ord(c) < 32 and c not in "\n\r\t"
        else json.dumps(c, ensure_ascii=False)[1:-1] for c in value
    ) + '"'


def serializer_checks(binary):
    # Golden structures derived from SPEC, not from the Rust implementation.
    examples = [
        ({}, ""),
        ([], "[]"),
        ({"a": [{"x": 1}, {"y": 2}]}, "a[2]:\n  - x: 1\n  - y: 2"),
        ({"a": [None, True, "null"]}, 'a[3]: null,true,"null"'),
        ([{"x": {"a": 1, "b": 2}}, {"x": {"b": 3, "a": 4}}],
         "[2]{x{a,b}}:\n  1,2\n  4,3"),
        ([[{"x": 1}, {"x": 2}]], "[1]:\n  - [2]:\n    - x: 1\n    - x: 2"),
        ([{"a": {}, "b": []}, None], "[2]:\n  - a:\n    b: []\n  - null"),
        ({"a,b": [{"x:y": 1}]}, '"a,b"[1]{"x:y"}:\n  1'),
    ]
    for value, expected in examples:
        check(binary, encode(value), expected)
    rng = random.Random(SEED)
    atoms = [None, True, False, 0, -17, 123, "", "null", "a,b", "é",
             "😀", "a\n\t", "a=b", "01", "#x", " a", "a ", "x\\b", "x\\f"]
    def token(value):
        return string_token(value) if isinstance(value, str) else json.dumps(value)
    for _ in range(200):
        columns = rng.sample(["a", "b", "c", "d", "e", "f"], rng.randrange(1, 7))
        rows = [{key: rng.choice(atoms) for key in columns} for _ in range(rng.randrange(1, 9))]
        expected_rows = [",".join(token(row[key]) for key in columns) for row in rows]
        for row in rows[1:]:
            keys = list(row)
            rng.shuffle(keys)
            reordered = {key: row[key] for key in keys}
            row.clear()
            row.update(reordered)
        indent = rng.choice([1, 2, 4, 8, 256])
        expected = f"[{len(rows)}]{{{','.join(columns)}}}:" + "".join(
            "\n" + " " * indent + row for row in expected_rows
        )
        check(binary, encode(rows), expected, "--indent", str(indent))
        check(binary, encode(rows), expected, "--indent", str(indent))
        chosen = list(reversed(columns))
        projected = f"[{len(rows)}]{{{','.join(chosen)}}}:" + "".join(
            "\n  " + ",".join(token(row[key]) for key in chosen) for row in rows
        )
        check(binary, encode({"data": rows}), projected, "--root", "data", "--fields", ",".join(chosen))
    print(f"TOON oracle: {len(examples)} structural goldens + 600 table/projection/repeat checks")


def main():
    if not __debug__:
        raise SystemExit("assertions are disabled (python -O); refusing to report a vacuous pass")
    binary = str(Path(sys.argv[1]).resolve())
    parser_checks(binary)
    serializer_checks(binary)


if __name__ == "__main__":
    main()
