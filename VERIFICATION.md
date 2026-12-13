English | [日本語](VERIFICATION.ja.md)

# toonify v0.1.0 Verification Record

This document records how `toonify` v0.1.0 is verified, which results have actually been observed, and what remains unverified. [`SPEC.md`](SPEC.md) is normative; this record does not change behavior.

Observed results and planned work are kept separate. A successful CI run is evidence for the listed inputs only; it is not a proof of correctness for all inputs, and case counts below are neither test-function counts nor code coverage.

## 1. Recorded CI Baseline

The most recent pipeline whose job logs were read in full before this document was written:

| Item | Value |
| --- | --- |
| Commit | `a860cce88b15d64f87ab937bc099085cdde4c029` |
| Pipeline | GitLab CI #3132606744 — success |
| Finished | 2026-11-30 13:07:43 UTC |
| `format-and-lint` | GitLab CI job 18488843142 — success |
| `native-tests` | GitLab CI job 18488843145 — success |
| `external-conformance` | GitLab CI job 18488843148 — success |

These runs were made on the project's former GitLab repository, which is being retired; the repository now lives on GitHub. The pipeline and job pages are not linked because they may stop being available. The IDs are kept for reference, and the results are recorded in this document.

Environment, taken from the job logs:

| Item | Value |
| --- | --- |
| Runner | GitLab.com SaaS Linux amd64 (log reports Intel Xeon Platinum 8581C) |
| Image | `rust:1.100.0` (`sha256:e84068000361bf3d4a5ba2b7647f62893528b1eb9f847d7a23b493f5ce8ea254`, Debian trixie) |
| Rust | 1.100.0 (`0ef1bc386` 2026-11-09), pinned by `rust-toolchain.toml` |
| Python | 3.13.5 (Debian package `3.13.5-1`), standard library only |
| Git | 2.47.3 |

The commit that adds this document also changes the verification scripts (§6). A document cannot name the commit that contains it, so the final pipeline for that commit, with its job IDs and counts, was GitLab CI pipeline #3141070873 (success). The scripts fail unless their totals match, so that run means 318 JSONTestSuite files and 134 passed / 26 skipped TOON fixtures (§4). The change was merged as GitLab merge request !1.

## 2. Rust Tests

`cargo test --workspace --locked` in job 18488843145 ran **25 test functions, 25 passed, 0 failed**:

| Target | Tests |
| --- | ---: |
| `src/lib.rs` unit tests (`lib`, `number`, `serialize` modules) | 5 |
| `src/main.rs` unit tests | 0 |
| `tests/cli.rs` executable-level tests | 20 |
| Doc tests | 0 |

The count includes the two CLI regression tests added after the first static audit: `attached_short_values_preserve_embedded_equals_signs` (T01) and `non_utf8_option_names_are_usage_errors_even_with_help` (T02). `format-and-lint` ran `cargo fmt --check` and `cargo clippy --all-targets -D warnings` with no findings.

## 3. Independent Python Verification (Stage 3-A)

These checks use only the Python standard library and treat the executable as a black box. Seeds are fixed, so the case lists are reproducible.

| Script | Check | Cases | Baseline result |
| --- | --- | ---: | --- |
| `scripts/verify.py` (seed 20261115) | Exact decimal oracle (`decimal`, 500-digit precision) | 5,000 numbers | passed |
| | Unicode/control-string preservation | 134 strings | passed |
| | Interactive stdin rejection and help bypass (pseudo-terminal) | 2 runs | passed |
| | Stdout and stats write failures (`/dev/full`) | 2 runs | passed |
| | Input read failure on a directory | 1 run | passed |
| `scripts/verify_independent.py` (seed 20261129) | JSON acceptance oracle: 26 fixed/boundary + 300 generated + 300 each of byte deletion, insertion and replacement | 1,226 inputs (449 accepted, 777 rejected) | passed |
| | TOON goldens derived from SPEC | 8 | passed |
| | Random uniform tables (indent 1/2/4/8/256, reordered later rows) run twice for determinism, plus `--root`/`--fields` projection | 200 tables × 3 = 600 comparisons | passed |

The JSON oracle is Python `json.loads` with SPEC-specific additions: duplicate decoded keys rejected (`object_pairs_hook`), `NaN`/`Infinity` rejected (`parse_constant`), unpaired surrogates rejected by re-encoding every string and key as UTF-8, and more than 128 nested containers rejected. `parse_int=str` and `parse_float=str` keep number lexemes as text, so no precision is lost in the oracle. Rejected inputs must produce exit 2, empty stdout and a non-empty diagnostic; accepted inputs must produce exit 0, empty stderr and UTF-8 stdout.

## 4. External Conformance Suites (Stage 3-B)

Both suites are cloned in CI at fixed full commit hashes. Each script compares the checkout's `HEAD` with a hash pinned in the script itself, and also requires the hash passed by CI to equal it.

| Suite | Repository | Pinned revision |
| --- | --- | --- |
| JSONTestSuite | <https://github.com/nst/JSONTestSuite> | `1ef36fa01286573e846ac449e8683f8833c5b26a` |
| TOON specification 4.4 | <https://github.com/toon-format/spec> | `07796958fad5af04b9436acbf570a351a890607c` |

### 4.1 JSONTestSuite (`test_parsing/*.json`, 318 files)

| Category | Expected exit | Files | Baseline result |
| --- | --- | ---: | --- |
| `y_` (upstream must accept) | 0 | 93 | 93 passed |
| `n_` (upstream must reject) | 2 | 188 | 188 passed |
| `i_` (implementation-defined) | Python oracle (§3) | 35 | 35 passed |
| SPEC duplicate-key exceptions | 2 | 2 | 2 passed |
| **Total** | | **318** | **318 passed, 0 failed** |

The two explicit exceptions are `y_object_duplicated_key.json` (`{"a":"b","a":"c"}`) and `y_object_duplicated_key_and_value.json` (`{"a":"b","a":"b"}`). RFC 8259 permits duplicate names, but SPEC §1.2 makes them exit 2. Failures are never added to this list automatically.

The oracle's verdicts for the 35 `i_` files follow from SPEC rules:

- 10 accepted: huge or tiny exponents and integers beyond machine range (`i_number_*`), because SPEC sets no numeric limit and uses exact decimal text.
- 23 rejected for encoding or surrogate reasons: invalid, truncated or overlong UTF-8, UTF-16 input with or without a BOM, ISO-8859-1 bytes, code points outside Unicode, and unpaired or inverted surrogates (`i_string_*`, `i_object_key_lone_2nd_surrogate.json`).
- 1 rejected for depth: `i_structure_500_nested_arrays.json` exceeds 128 containers.
- 1 rejected for a UTF-8 byte-order mark: `i_structure_UTF-8_BOM_empty_object.json`. The JSON grammar has no BOM, and the implementation does not skip one. SPEC does not name this case explicitly (see §7).

### 4.2 TOON Encoder Fixtures (`tests/fixtures/encode`, 160 cases)

The recorded baseline (job 18488843148) was **128 passed, 32 skipped, 0 failed**. The 32 skips were:

- 18 non-comma delimiter cases (17 in `delimiters.json`, 1 in `arrays-tabular.json`). SPEC §2 fixes comma as the document delimiter, and the CLI has no delimiter option.
- All 14 cases in `objects-keyed.json`, skipped as a whole file. SPEC §2 does not enable keyed tabular objects (upstream §9.5).

The audit in §6 found the whole-file skip too broad. Six cases in `objects-keyed.json` check that objects stay in ordinary nested form, which is in scope for this SPEC, and the current executable already passes them. The revised `verify_upstream.py` therefore skips only named cases and expects exactly **134 passed and 26 skipped** at the pinned revision:

| Reason | Count | Cases |
| --- | ---: | --- |
| Non-comma delimiter (`\|` or tab), SPEC §2 | 19 | 17 in `delimiters.json`; `arrays-tabular.json`: "uses the active delimiter inside nested field groups"; `objects-keyed.json`: "uses the active delimiter in keyed headers and entry-row cells" |
| Keyed tabular output, SPEC §2 | 7 | `objects-keyed.json`: "encodes objects of uniform objects in keyed tabular form", "encodes an eligible root object with a keyless keyed header", "collapses uniform nested object columns inside keyed headers", "orders fields by the first entry value's encounter order", "quotes entry keys per key encoding", "quotes entry-row cells containing the active delimiter", "emits a keyed header on the hyphen line when it is the first field of a list item" |

The newly compared cases are "keeps single-entry objects in nested form", "keeps objects in nested form when entry values have differing key sets", "keeps objects in nested form when a value is primitive", "keeps objects in nested form when an entry value contains an array", "never encodes an anonymous array element in keyed tabular form" and "keeps an object of empty objects out of keyed tabular form". The script prints every skipped case with its reason and fails if any total differs.

Fixture inputs are decoded by Python as floats. A check against the pinned revision found that every number literal in the fixtures survives the float round trip exactly, so no fixture input is altered.

### 4.3 Totals

| Verification | Cases or comparisons | Source |
| --- | ---: | --- |
| Exact decimal oracle | 5,000 | baseline job log |
| JSON syntax and mutation oracle | 1,226 | baseline job log |
| TOON structure, table and determinism | 608 | baseline job log |
| JSONTestSuite | 318 | baseline job log |
| TOON encoder fixtures | 128 (baseline) → 134 (revised script) | baseline log; final run: GitLab CI #3141070873 (§1) |
| **Sum** | **7,280 (baseline) → 7,286 (revised)** | |

These sums add numbers, input documents and output comparisons of different kinds. They are not test-function counts or code coverage.

## 5. Reproducing

```sh
cargo test --workspace --locked
cargo build --workspace --locked
python3 scripts/verify.py target/debug/toonify
python3 scripts/verify_independent.py target/debug/toonify

git clone --no-checkout https://github.com/nst/JSONTestSuite.git external-fixtures/json
git -C external-fixtures/json checkout --detach 1ef36fa01286573e846ac449e8683f8833c5b26a
git clone --no-checkout https://github.com/toon-format/spec.git external-fixtures/toon
git -C external-fixtures/toon checkout --detach 07796958fad5af04b9436acbf570a351a890607c
python3 scripts/verify_jsonsuite.py target/debug/toonify external-fixtures/json 1ef36fa01286573e846ac449e8683f8833c5b26a
python3 scripts/verify_upstream.py target/debug/toonify external-fixtures/toon 07796958fad5af04b9436acbf570a351a890607c
```

Run the verifiers without `-O`. Under `-O`, `verify.py` and `verify_independent.py` now refuse to run, because their checks are `assert` statements.

## 6. Verification-Script Audit (Stage 3-B-3)

| ID | Severity | Finding | Resolution |
| --- | --- | --- | --- |
| A1 | MAJOR | CI wrote the JSONTestSuite checkout's own `HEAD` to `json-revision.txt` and passed it back as the expected hash, so the comparison could not fail. The checkout used the short hash `1ef36fa`. | Fixed: the full hash is pinned in the script and in a CI variable, and both must equal the checkout's `HEAD`. `json-revision.txt` is kept as evidence, and `toon-revision.txt` is added. |
| A2 | MAJOR | `verify.py` and `verify_independent.py` check results with `assert`. Under `python -O` or `PYTHONOPTIMIZE`, `verify_independent.py` printed its full success summary and exited 0 against a binary that did nothing. Log text alone could not show that the checks ran. | Fixed: both scripts exit non-zero when assertions are disabled. New CI steps require that refusal. |
| A3 | MAJOR | `verify_upstream.py` skipped all of `objects-keyed.json`, including 6 in-scope cases that keep objects in nested form. | Fixed: only 7 named keyed-output cases are skipped. Result: 134 passed, 26 skipped. |
| A4 | MINOR | The regular expression `\[\d+:` used as a skip rule could also match ordinary expected text. At the pinned revision it matched only keyed cases already skipped, so no result changed. | Removed. Skips are now explicit and printed per case. |
| A5 | MINOR | Neither external script checked its totals. A partial checkout or reclassification could pass with fewer cases, and unknown fixture options were ignored. | Fixed: exact per-category totals for the pinned revisions, a check that every listed exception exists, and rejection of unknown fixture options. |
| A6 | FOLLOW-UP | `git diff --check` in `format-and-lint` compares the clean CI working tree with the index, so it checks nothing. | Not changed. A whole-tree whitespace check could fail on existing documents and belongs in a separate change. |
| A7 | FOLLOW-UP | Accepted JSONTestSuite inputs are checked for exit code, empty stderr and UTF-8 output, not for TOON content. | Documented limitation. |

Checked and found sound (VERIFIED): the two duplicate-key exceptions; the `i_` oracle against SPEC; the UTF-8, surrogate, duplicate-key and 127/128/129 depth boundaries in the oracle and fixed cases; `parse_int=str`/`parse_float=str`; float round trips in upstream fixtures; detection of timeouts (`TimeoutExpired` is caught or propagated), crashes (non-zero or negative exit codes) and empty fixture sets; stale executables (each CI job builds in a fresh clone, and only `CARGO_HOME` is cached, not `target/`); fixed seeds; all three jobs blocking (`allow_failure: false`); and diagnostics on failure.

Before committing, the revised scripts were run against the pinned fixtures with a local build of the same sources (Rust 1.97.0, Python 3.13). They reproduced the baseline counts exactly, gave 134/26 for the TOON fixtures, and failed as intended for a wrong revision argument, a short hash, a checkout at a different commit, a removed fixture file, `-O`, and a do-nothing binary. This local run is supplementary. Only the CI run is the recorded result.

## 7. Limitations and Unverified Items

- **Oracle independence.** The Python oracle was written separately from the Rust parser, but both encode the same author's reading of SPEC. They agreeing does not rule out a shared misreading.
- **No coverage-guided fuzzing or property-based testing** (planned stage 3-C). Mutation testing is single-byte and seeded, not exhaustive.
- **No TOON decoder round trip.** Output is checked against goldens and SPEC-derived expectations, not decoded back.
- **The BOM rejection** in §4.1 is implementation-defined and should be made explicit in SPEC in a later change.
- **Performance.** The provisional 30 MB peak-RSS target is not met for node-heavy inputs (71.26 MB and 172.26 MB when re-measured with Rust 1.100.0 in GitLab CI; see [`PERFORMANCE.md`](PERFORMANCE.md)). Cold-start latency has not been measured.
- **Portability.** Only native x86_64 Linux (glibc) runs in CI. Earlier cross-builds (x86_64/aarch64 musl, macOS and Windows compile checks) predate the Rust 1.100.0 pin and are not results for the current commit. macOS, Windows and ARM runtime tests, and byte-identical output across architectures, remain outstanding.
- **Distribution.** No release binaries, tags or license text files have been produced.

Releasing v0.1.0 is a separate step and needs explicit approval.
