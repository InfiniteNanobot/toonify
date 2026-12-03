English | [日本語](PERFORMANCE.ja.md)

# v0.1.0 Verification Baseline

These are local development results, not a release-wide performance or portability guarantee.

## Environment and Method

- CPU: Intel Core Ultra 5 235U; 14 logical CPUs visible.
- OS: Linux `6.18.33.2-microsoft-standard-WSL2`, x86_64, glibc 2.39.
- Compiler for measurements: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`.
- Build: `cargo build --release --locked`, LTO, one codegen unit, stripped binary; no external crates.
- Command: `python3 scripts/benchmark.py target/release/toonify`.
- Each workload runs in one new process with file stdin and `/dev/null` stdout. Wall time includes binary process creation through exit, not input generation or Python worker startup.
- Peak RSS uses Unix `wait4` from a fresh Python worker. It is an **upper bound**, including any inherited pre-exec worker RSS; small processes may therefore be reported at the worker's memory floor. A fresh worker prevents the large input generator's memory from dominating this floor.
- Inputs and executable pages may already be cached. These are warm-launch measurements, not verified cold-cache startup. Single-run workload times are observations, not statistically stable thresholds.
- Units below are decimal MB (`1 MB = 1,000,000 bytes`). The script reports exact bytes and SHA-256 hashes.

## Recorded Workloads

| Shape | Input bytes | Process elapsed | Peak RSS upper bound |
| --- | ---: | ---: | ---: |
| One string with 9,999,998 ASCII `x` characters | 10,000,000 | 20.718 ms | 17.39 MB |
| Repeated `{"id":12345,"name":"Alice","status":"active"}` rows | 9,999,987 | 103.170 ms | 71.14 MB |
| Array of 4,999,999 zero values | 9,999,999 | 297.799 ms | 172.04 MB |

The median of 20 warm `{}` process launches was 1.0545 ms. This does not establish the under-15-ms **cold-start** target.

Hashes from this run:

```text
large_string     aa27eef0f6272bc0b9885e0a47ee9143d3df9f43613a663adc59d8a90b8ccd95
uniform_rows     0005df3728818f7fa33197b67ac769c83fbf884048ae9de7536f1077f9cee5dd
tiny_primitives  b814837d2ce34ca817021bed2cc671f0fe17256ef55a49619b8e6b14411fb4f9
```

The 30 MB RSS target is **not met by this baseline for node-heavy inputs**. Buffering a borrowed-string value tree avoids string copies but not per-value/vector overhead. A compact arena or multi-pass validation/serialization would be follow-up work, with explicit tradeoffs for projection and table discovery. No universal compression ratio is claimed.

## Correctness and Portability Checks

- Current pinned Rust 1.100.0: formatting, Clippy with warnings denied, all 23 native Rust tests, and the independent Python verifier passed. The tests and verifier were also rerun in a fresh target directory to rule out stale executables. The previously recorded performance measurements have not been rerun on 1.100.0.

- Historical native x86_64 Linux checks: 23 Rust tests passed; formatting and Clippy passed with warnings denied, on both Rust 1.85.0 and 1.99.1, before the toolchain was pinned to 1.100.0. These historical measurements do not establish compatibility or performance for the currently pinned toolchain.
- The independent Python verifier passed 5,000 seeded decimal cases, control/Unicode preservation, TTY rejection/help bypass, input read errors, stdout write errors, and stats write errors.
- Linux x86_64 musl: release artifact built and identified as static PIE; the 23 Rust tests and independent verifier passed.
- Linux aarch64 musl: static release artifact cross-built with `--config 'target.aarch64-unknown-linux-musl.linker="rust-lld"'`; **not executed**, because no ARM runner is available.
- macOS x86_64/aarch64 and Windows x86_64 MSVC: `cargo check --workspace --locked --target TARGET` passed. Linking and runtime tests were **not** performed; the necessary native SDKs/runners are unavailable here.
- Pinned upstream encoding fixtures: **128 passed**, **32 skipped** for intentionally unsupported keyed objects or non-comma delimiter options. This is not full upstream conformance or decoder validation. Fixtures were checked out at `07796958fad5af04b9436acbf570a351a890607c`, not executed as code or copied into this repository.

To repeat the optional upstream comparison using a trusted local checkout:

```sh
python3 scripts/verify_upstream.py target/release/toonify /path/to/toon-format-spec
```

The script rejects a different checkout revision. Numeric CLI cases additionally use the independent decimal oracle, rather than relying solely on upstream fixture values loaded through Python's host numeric types.

Cross-architecture golden equality, macOS/Windows executable tests, true cold-start latency, and memory-target optimization remain release-verification work. GitLab CI runs formatting, Clippy, and native Linux tests only, reusing the test-built executable for the Python verifier. It does not build or publish distribution binaries. Its remote execution has not been observed in this local session.
