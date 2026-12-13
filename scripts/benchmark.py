"""Reproducible Unix process measurements, not a cold-cache benchmark."""

import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile
import time

RUNS = 5
# Differences smaller than this are treated as noise around the floor.
FLOOR_MARGIN_BYTES = 1 << 20


def measure(binary, payload):
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "input.json"
        path.write_bytes(payload)
        return json.loads(subprocess.check_output(
            [sys.executable, __file__, "--worker", binary, str(path)], text=True
        ))


def measure_file(binary, path):
    with open(path, "rb") as source:
        start = time.perf_counter_ns()
        child = subprocess.Popen([binary], stdin=source, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        _, status, usage = os.wait4(child.pid, 0)
        elapsed = (time.perf_counter_ns() - start) / 1_000_000
        child.returncode = os.waitstatus_to_exitcode(status)
        diagnostics = child.stderr.read()
        child.stderr.close()
        if child.returncode:
            raise RuntimeError(diagnostics.decode())
        rss = usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024
        return {"elapsed_ms": round(elapsed, 3), "peak_rss_upper_bound_bytes": rss}


def cpu_model():
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.exists():
        for line in cpuinfo.read_text().splitlines():
            if line.startswith("model name"):
                return line.split(":", 1)[1].strip()
    return platform.processor() or "unknown"


def main():
    if not hasattr(os, "wait4"):
        raise SystemExit("Per-process peak RSS measurement requires Unix wait4")
    binary = str(Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/toonify").resolve())
    row = b'{"id":12345,"name":"Alice","status":"active"}'
    count = (10_000_000 - 1) // (len(row) + 1)
    workloads = {
        "large_string": b'"' + b"x" * 9_999_998 + b'"',
        "uniform_rows": b"[" + b",".join([row] * count) + b"]",
        "tiny_primitives": b"[" + b"0," * 4_999_998 + b"0]",
    }
    small = [measure(binary, b"{}") for _ in range(20)]
    # wait4 reports max(inherited pre-exec RSS, toonify's own peak). The
    # empty-input runs expose that inherited floor: a workload value at or
    # below it is only an upper bound, while a value above it is the
    # executable's own peak.
    floor = max(x["peak_rss_upper_bound_bytes"] for x in small)
    report = {
        "os": platform.platform(),
        "cpu": cpu_model(),
        "logical_cpus": os.cpu_count(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "build": "cargo build --release --locked; LTO; one codegen unit; stripped",
        "method": "one child per workload from a fresh Python worker; file stdin; stdout /dev/null; wait4 RSS is an upper bound including inherited pre-exec worker RSS; wall time includes binary launch but excludes worker launch; warm filesystem, not cold cache",
        "small_input_launch_ms_median": statistics.median(x["elapsed_ms"] for x in small),
        "measurement_floor_rss_bytes": floor,
        "runs_per_workload": RUNS,
        "workloads": {},
    }
    for name, payload in workloads.items():
        runs = [measure(binary, payload) for _ in range(RUNS)]
        elapsed = [run["elapsed_ms"] for run in runs]
        peak = max(run["peak_rss_upper_bound_bytes"] for run in runs)
        report["workloads"][name] = {
            "input_bytes": len(payload),
            "sha256": hashlib.sha256(payload).hexdigest(),
            "elapsed_ms_median": statistics.median(elapsed),
            "elapsed_ms_min": min(elapsed),
            "elapsed_ms_max": max(elapsed),
            "peak_rss_upper_bound_bytes": peak,
            "peak_rss_above_floor": peak > floor + FLOOR_MARGIN_BYTES,
        }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--worker":
        print(json.dumps(measure_file(sys.argv[2], sys.argv[3])))
    else:
        main()
