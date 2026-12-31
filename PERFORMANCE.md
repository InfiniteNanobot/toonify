English | [日本語](PERFORMANCE.ja.md)

# v0.1.0 Performance Record

This document records measured performance of `toonify` v0.1.0. The targets in [`SPEC.md`](SPEC.md) §5 are provisional, not release guarantees. Correctness evidence is recorded separately in [`VERIFICATION.md`](VERIFICATION.md).

The measurements below were taken on the project's former GitLab repository, which is being retired. The repository now lives on GitHub, and the commit hashes and CI identifiers in this document refer to the GitLab history. The pipeline, job and `benchmark.json` artifact are not linked because they may stop being available; the figures in this document are the record.

## 1. Current Measurement (Rust 1.100.0)

| Item | Value |
| --- | --- |
| Commit | GitLab commit `17a447c560be41a78672e4c99023c11817b9c209` (branch `perf/optimization`; Rust sources identical to GitLab `main` at `81991bb3`) |
| Pipeline / job | GitLab CI pipeline #3156065262, `benchmark` job 18669282484 (report was kept as the `benchmark.json` artifact) |
| Date | 2026-12-05 (UTC) |
| Compiler | `rustc 1.100.0 (0ef1bc386 2026-11-09)`, image `rust:1.100.0` |
| Build | `cargo build --release --locked`; LTO, one codegen unit, stripped; no external crates |
| Machine | GitLab.com SaaS runner: Intel Xeon Platinum 8581C @ 2.10GHz, 2 logical CPUs, Linux 6.12.113 (glibc 2.41 in the image), shared virtual machine |

### Method

- `python3 scripts/benchmark.py target/release/toonify`. Each workload runs five times; each run is one new process with file stdin and `/dev/null` stdout.
- Elapsed time covers process creation through exit. It excludes input generation and Python worker startup. Runs are warm (input and executable may be cached), so they say nothing about cold-cache start-up.
- Peak RSS comes from Unix `wait4`. The kernel reports the larger of the RSS inherited from the spawning Python worker and the executable's own peak. Twenty empty-input (`{}`) runs measure that inherited **floor**. A workload value more than 1 MiB above the floor is the executable's own peak; a value at or below it is only an upper bound.
- Units are decimal MB (1 MB = 1,000,000 bytes). The JSON report has exact bytes.

### Results

Measurement floor: **18.97 MB**. Median warm launch of `{}` (20 runs): **1.396 ms**.

| Workload | Input bytes | Elapsed median (min–max) | Peak RSS | Against the 30 MB target |
| --- | ---: | ---: | ---: | --- |
| `large_string`: one string of 9,999,998 ASCII `x` | 10,000,000 | 30.121 ms (28.691–31.226) | ≤ 18.80 MB (at floor; upper bound) | met |
| `uniform_rows`: 217,391 copies of `{"id":12345,"name":"Alice","status":"active"}` | 9,999,987 | 148.001 ms (146.716–149.534) | 71.26 MB | **not met** |
| `tiny_primitives`: array of 4,999,999 zeros | 9,999,999 | 456.208 ms (449.811–463.627) | 172.26 MB | **not met** |

Input hashes (SHA-256):

```text
large_string     aa27eef0f6272bc0b9885e0a47ee9143d3df9f43613a663adc59d8a90b8ccd95
uniform_rows     0005df3728818f7fa33197b67ac769c83fbf884048ae9de7536f1077f9cee5dd
tiny_primitives  b814837d2ce34ca817021bed2cc671f0fe17256ef55a49619b8e6b14411fb4f9
```

A shared CI runner is not a quiet benchmark machine. Treat the elapsed times as observations, not thresholds. Peak RSS is much less sensitive to machine load.

A second run of the same job (GitLab job 18669342766, same runner type) gave the same picture: floor 18.97 MB; `large_string` ≤ 18.93 MB; `uniform_rows` 71.34 MB; `tiny_primitives` 172.18 MB.

## 2. Status of the SPEC §5 Targets

| Target | Status |
| --- | --- |
| Cold start under 15 ms | **Not measured.** The 1.396 ms figure is a warm launch. A cold-cache measurement needs control over the page cache, which the CI runner does not provide. |
| Peak RSS under 30 MB for inputs up to 10 MB | **Met** for a single large string. **Not met** for node-heavy inputs (71.26 MB and 172.26 MB above). |
| Bit-identical output across architectures | Not measured here (see `VERIFICATION.md` §7). |

## 3. Where the Memory Goes

The implementation keeps the whole input buffer and builds a value tree that borrows unescaped strings and number text from it. The buffer costs about the input size (10 MB here). The tree costs a fixed amount per value:

- One value (`json::Value`) is 32 bytes. One object member (name plus value) is 56 bytes. These sizes were read with `std::mem::size_of` on the same type definitions using a local Rust 1.97 build; Rust does not guarantee layout across compiler versions.
- `tiny_primitives`: 4,999,999 values × 32 bytes ≈ 160 MB, plus the 10 MB buffer ≈ 170 MB, against 172.26 MB measured.
- `uniform_rows`: each row needs one 32-byte value and a member vector whose first allocation holds four 56-byte members (224 bytes), plus allocator overhead of roughly 16 bytes. 217,391 rows × about 272 bytes ≈ 59 MB, plus the 10 MB buffer ≈ 69 MB, against 71.26 MB measured.

The estimates explain nearly all of the measured peaks, so the gap to the target comes from the per-value tree, not from a leak or an output buffer. Even halving the value size would leave `tiny_primitives` near 90 MB. Meeting 30 MB for node-heavy input would need a design that does not build a per-value tree, for example writing TOON directly from the validated input buffer in a second pass. That is a substantial redesign of serialization and projection. On 2026-12-05 it was decided to record these measurements only and not to optimize in this change. The SPEC §5 targets stay as written and remain provisional.

Elapsed time was not profiled. `tiny_primitives` is the slowest workload per byte, but this record does not attribute that time to a specific function.

## 4. Earlier and Supplementary Measurements

These are kept for comparison. They are not results for the current commit or toolchain.

| Source | Compiler / environment | `large_string` | `uniform_rows` | `tiny_primitives` | `{}` launch median |
| --- | --- | ---: | ---: | ---: | ---: |
| Original baseline (single run per workload) | Rust 1.99.1; Intel Core Ultra 5 235U, WSL2 Linux 6.18, glibc 2.39 | 20.718 ms, ≤ 17.39 MB | 103.170 ms, 71.14 MB | 297.799 ms, 172.04 MB | 1.0545 ms |
| Local cross-check, 2026-12-05 (5 runs, medians) | Rust 1.97.0; Intel Xeon @ 2.10GHz, 2 logical CPUs, Linux 6.18, glibc 2.39; floor 17.06 MB | 29.558 ms, ≤ 17.08 MB | 148.519 ms, 71.34 MB | 541.770 ms, 205.70 MB | 1.568 ms |

`uniform_rows` agrees across all three environments. `tiny_primitives` reached 205.70 MB in the local cross-check against about 172 MB elsewhere; the cause was not investigated. The CI measurement in §1 is the record for Rust 1.100.0.

## 5. Reproducing

```sh
cargo build --release --locked
python3 scripts/benchmark.py target/release/toonify > benchmark.json
```

The script requires Unix `wait4`. The `benchmark` job in `.gitlab-ci.yml` runs this script, automatically on `perf/*` branches and manually elsewhere; it is `allow_failure: true` and never gates a merge. The repository has moved to GitHub and has no GitHub workflow yet, so run the commands above locally until CI is set up there.

## 6. Correctness and Portability

Current correctness results (Rust tests, independent oracles, JSONTestSuite and the pinned TOON fixtures) are in [`VERIFICATION.md`](VERIFICATION.md). The following portability checks predate the Rust 1.100.0 pin and have **not** been repeated for the current commit:

- Native x86_64 Linux with Rust 1.85.0 and 1.99.1: formatting, Clippy with warnings denied, and the Rust tests of that time passed.
- Linux x86_64 musl: release artifact built and identified as static PIE; the Rust tests and the independent verifier passed.
- Linux aarch64 musl: static release artifact cross-built with `--config 'target.aarch64-unknown-linux-musl.linker="rust-lld"'`; **not executed**, because no ARM runner was available.
- macOS x86_64/aarch64 and Windows x86_64 MSVC: `cargo check --workspace --locked --target TARGET` passed. Linking and runtime tests were **not** performed.

Cross-architecture golden equality, macOS/Windows/ARM executable tests and cold-start latency remain open. The CI configuration builds no distribution binaries.
