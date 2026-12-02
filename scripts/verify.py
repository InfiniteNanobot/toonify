"""Independent CLI acceptance checks; run after cargo build --release."""

import decimal
import json
import os
from pathlib import Path
import random
import subprocess
import sys


def invoke(binary, data, *args):
    return subprocess.run([binary, *args], input=data, capture_output=True, timeout=10)


def canonical_decimal(raw):
    with decimal.localcontext() as ctx:
        ctx.prec = 500
        number = decimal.Decimal(raw)
        if not number:
            return "0"
        number = number.normalize()
        if decimal.Decimal("0.000001") <= abs(number) < decimal.Decimal("1e21"):
            return format(number, "f")
        coefficient, exponent = format(number, "E").split("E")
        return f"{coefficient}e{int(exponent):+d}"


def verify(binary):
    rng = random.Random(20261115)
    numbers = []
    for _ in range(5000):
        digits = str(rng.randrange(10**60))
        point = rng.randrange(1, len(digits) + 1)
        mantissa = digits[:point]
        if point < len(digits):
            mantissa += "." + digits[point:]
        numbers.append(("-" if rng.randrange(2) else "") + mantissa + f"e{rng.randrange(-100, 101):+d}")
    result = invoke(binary, ("[" + ",".join(numbers) + "]").encode())
    expected = "[5000]: " + ",".join(map(canonical_decimal, numbers))
    assert result.returncode == 0, result.stderr
    assert result.stdout == expected.encode(), "decimal oracle mismatch"
    assert not result.stderr
    print("5,000 seeded exact-decimal cases: passed")

    strings = [chr(c) for c in range(128)] + ["😀", "é", "e\u0301", "\u0085", "\ufeff", "\u00a0"]
    for text in strings:
        result = invoke(binary, json.dumps(text).encode())
        assert result.returncode == 0, (text, result.stderr)
        assert b"\n" not in result.stdout
        if result.stdout.startswith(b'"'):
            assert json.loads(result.stdout) == text
        else:
            assert result.stdout.decode() == text
    print("Unicode/control-string preservation: passed")

    if os.name == "posix":
        import pty

        master, slave = pty.openpty()
        try:
            result = subprocess.run([binary], stdin=slave, capture_output=True, timeout=5)
            assert result.returncode == 1, result
            assert not result.stdout
            assert b"Usage:" in result.stderr
            result = subprocess.run([binary, "--help"], stdin=slave, capture_output=True, timeout=5)
            assert result.returncode == 0 and result.stdout.startswith(b"toonify")
        finally:
            os.close(master)
            os.close(slave)
        print("Interactive stdin rejection and help bypass: passed")

        if Path("/dev/full").exists():
            with open("/dev/full", "wb") as sink:
                result = subprocess.run([binary], input=b"true", stdout=sink, stderr=subprocess.PIPE, timeout=5)
            assert result.returncode == 4, result
            with open("/dev/full", "wb") as sink:
                result = subprocess.run([binary, "--stats"], input=b"true", stdout=subprocess.PIPE, stderr=sink, timeout=5)
            assert result.returncode == 4 and result.stdout == b"true", result
            print("Stdout and stats write failures: passed")
        result = invoke(binary, b"true", ".")
        assert result.returncode == 1 and not result.stdout, result
        print("Input read failure after opening a directory: passed")
    else:
        print("Unix TTY/device checks: skipped on this platform")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions are disabled (python -O); refusing to report a vacuous pass")
    verify(str(Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/toonify").resolve()))
