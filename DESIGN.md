English | [日本語](DESIGN.ja.md)

# toonify Design

## 1. Purpose and Status

This document describes the Rust v0.1.0 implementation in `crates/toonify`. [`SPEC.md`](SPEC.md) is authoritative; [`README.md`](README.md) describes usage. The earlier requirements-only design has been replaced with the implemented boundaries and explicit decisions. Target-platform builds and performance targets are not automatically verified by a successful native build.

Explicit project rules override upstream optional behavior. Referenced layout rules are pinned to [TOON 4.4, commit `07796958fad5af04b9436acbf570a351a890607c`](https://github.com/toon-format/spec/blob/07796958fad5af04b9436acbf570a351a890607c/SPEC.md). Keyed tabular objects, numeric approximation/stringification, and a TOON decoder are out of scope.

## 2. Repository and Logical Pipeline

```text
crates/toonify/src/main.rs       CLI, input selection, process streams
crates/toonify/src/lib.rs        reusable conversion lifecycle, errors, metrics
crates/toonify/src/json.rs       ordered JSON representation and validation
crates/toonify/src/number.rs     exact decimal normalization
crates/toonify/src/transform.rs  path syntax, selection, recursive projection
crates/toonify/src/serialize.rs  deterministic TOON writer
crates/toonify/tests/cli.rs      executable-level acceptance tests
```

```text
CLI validation -> help/version OR input resolution
  -> read entire input -> UTF-8 / complete JSON validation
  -> root selection -> recursive projection -> shape-aware serialization
  -> stdout flush -> optional stats on stderr
```

There are no external Rust dependencies. The application uses standard-library process I/O; the library accepts `Read` and `Write` implementations and does not access process streams itself. This permits injected read/write failures without depending on OS-specific fixtures.

## 3. Implemented Responsibilities

### 3.1 CLI and Input Resolution

The documented options and short aliases are supported. Value options accept separate values, long `=value`, and attached short values. Repeated options, extra positionals, invalid UTF-8 option values, and unknown flags are usage errors. File paths remain OS strings, so non-UTF-8 paths work where the OS supports them. `--` ends option parsing; `-` names a file rather than stdin.

All arguments are validated first. Help takes precedence over version and prints to stdout without reading input; invalid arguments still fail. Conversion uses a named file in preference to stdin. Without a file, interactive stdin produces usage on stderr and exit 1. Indentation is an ASCII decimal integer from 1 to 256, default 2.

### 3.2 Complete JSON Validation

The parser consumes exactly one complete value with only JSON whitespace around it. Invalid UTF-8, malformed or incomplete JSON, trailing data, duplicate decoded names, and unpaired surrogates are parse errors. Valid escaped surrogate pairs become Unicode scalar values. No Unicode normalization is performed.

The representation preserves object encounter order in vectors. Plain strings, names, and number lexemes borrow the UTF-8 input; escaped strings allocate decoded storage. A per-object hash set detects duplicate names but is never used to determine output order. Duplicate checking includes data excluded by subsequent root selection or projection.

At most 128 simultaneously nested arrays/objects are accepted; scalars do not add a level. Exceeding this documented safety limit returns parse error 2 rather than recursing without a bound. Input byte size and number length have no configured caps. Allocation failure remains a runtime/OS limitation.

### 3.3 Exact Decimal Normalization

Numbers are never converted through binary floating point. The writer separates sign, coefficient, decimal-point position, and exponent. It removes insignificant coefficient zeros, adjusts the exponent with signed decimal-string arithmetic, and selects plain notation for `1e-6 <= abs(value) < 1e21`. Other nonzero numbers use one leading digit, lowercase `e`, an explicit exponent sign, and no insignificant zeros. All signed zeros become `0`.

The exponent is not constrained to a machine integer. Only the small plain-notation range is converted to an integer for decimal placement; enormous exponents remain decimal strings instead of expanding into huge zero-filled buffers.

### 3.4 Root Selection

Path tokenization accepts only `\.` and `\\` escapes. Unescaped dots separate tokens, including empty tokens; an empty path selects an empty-name member rather than the whole document. Objects match literal keys, including numeric tokens. Arrays require canonical ASCII nonnegative indices; overflow and out-of-range indices are path errors, not panics. Traversal through a scalar fails with code 3.

Root resolution validates the full path before taking ownership of the selected value and dropping unselected values. It does not change the selected subtree's order. This runs before projection.

### 3.5 Projection

A single exact comma-delimited field sequence applies recursively to every retained, non-empty all-object array. Names are not trimmed; duplicates and empty entries are usage errors. Commas and empty names cannot be requested, because there is no field escape syntax.

Each object-array element retains existing declared members in declared order; missing members are not created. Ordinary objects and elements of mixed arrays are not directly projected, but traversal still reaches object arrays inside them. Removed values are not traversed. Projection is applied before table assessment, even when the result uses list form.

### 3.6 Shape- and Position-Aware Serialization

The serializer writes incrementally to a supplied writer and never prints diagnostics. Output is UTF-8 without BOM, comma-delimited throughout, with LF separators, no blank/trailing-space lines, and no final newline. String values and keys use the separate quoting and escaping rules of `SPEC.md` §2.1. A dot in an output key remains literal; quoted header names do not contribute structural delimiters.

- Root scalars emit directly. Nested objects open with `key:` and indent their members one level.
- Empty objects emit no bytes at the root, `key:` as members, or bare `-` as list items.
- Empty arrays emit `[]` at the root, `key: []` as members, or `- [0]:` as list items.
- Non-empty primitive arrays emit inline under a length header.
- Tables require non-empty objects with identical key sets and recursively uniform primitive/object columns. Array-valued columns, empty-object columns, or object/primitive mixtures force list form. Different primitive types, including null, may share a column.
- Table headers use the first projected object's encounter order recursively; each row looks up values in that header order rather than each row object's own order. A lookup tries the same position first and builds a temporary hash index only when the member order differs, so wide rows are not rescanned for every column.
- An array that is itself a list item uses recursive list form rather than a keyless table. A keyed array field of a list-item object can still be tabular.
- A non-empty object's first field stands on the hyphen line. With hyphen depth `d`, later fields stand at `d+1` and content opened by the first keyed field at `d+2`. A keyless array header's items instead stand at `d+1`.

### 3.7 Errors, Output Completion, and Stats

| Code | Condition |
| --- | --- |
| 0 | Completed conversion, or successful help/version. |
| 1 | CLI, input open/read, or interactive-stdin error. |
| 2 | UTF-8/JSON validation error, including the nesting limit. |
| 3 | Root resolution failure. |
| 4 | Stdout write/flush failure, or requested stats write failure. |

Error precedence follows the pipeline. Usage, input, parse, and path errors leave stdout empty. Output is not atomic: a late failure can leave partial TOON bytes. Short writes are retried. All pending stdout data must be flushed before reporting success; Rust's standard executable runtime ignores SIGPIPE so broken pipes become I/O errors and exit 4. A diagnostic write failure does not replace the original failure code.

A counting writer tracks bytes accepted by the output writer. Stats are only emitted after successful stdout flush, so buffered bytes are confirmed written before their counts are reported. Stats are absent on failed conversions and help/version. A requested stats write failure exits 4 after complete TOON output.

Raw input counts include surrounding JSON whitespace. Estimated tokens are independently floored byte counts divided by four; both displayed percentages deliberately use the byte delta. Percentages use integer arithmetic with nearest rounding, ties away from zero, and no negative zero. Grouping and decimal separators are locale-independent. Elapsed time uses a monotonic clock from input reading through stdout flush, excluding the report.

## 4. Verification

Run:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python3 scripts/verify.py target/release/toonify
```

Rust tests exercise CLI parsing, stream separation, named input, exact golden bytes, projection and root interaction, UTF-8/JSON failures, decimal boundary cases, nested tables, positional exceptions, and output failures. Injected writers test short writes and final flush failures; injected readers test input failure. The Python verifier uses an independent decimal oracle and Unix-specific TTY/I/O checks where available.

Important acceptance distinctions include decoded duplicate names even outside the selected root; missing projected fields becoming empty objects rather than null; rows with different source key orders following the header; a list-item array differing from a keyed list-item field; and an empty root object producing `-100.00%` stats with no stdout bytes.

Review lessons: do not infer the active CLI option from an unchecked UTF-8 byte slice; do not treat a short write as complete; distinguish upstream referenced rules from unrelated upstream features; do not claim cross-platform or performance conformance from native correctness tests alone.

## 5. Performance and Release Verification

The implementation buffers input and retains a borrowed-string ordered value tree; output is streamed through a buffered writer. Whole-document validation, order preservation, and arbitrary field projection favor this straightforward baseline over a partially validating stream. Many tiny values or members still have substantial per-node overhead; the 30 MB RSS target is provisional, not guaranteed for every shape of a 10 MB document.

Use `python3 scripts/benchmark.py target/release/toonify` on Unix to report reproducible workloads, exact input sizes, elapsed process time, and per-child peak RSS. Report CPU, OS, compiler, and release flags with results. Warm process launches are not proof of the cold-start target. Native measurements do not establish cross-architecture byte equality.

Release targets remain static Linux musl (`x86_64`, `aarch64`), macOS (`x86_64`, `aarch64`), and Windows (`x86_64`). See the build commands in `README.md`. Run the same golden tests on each native target before publishing; artifact availability and target performance are release checks, not claims made by source implementation alone.

## 6. References

- [`SPEC.md`](SPEC.md): normative requirements and resolved v0.1.0 behavior.
- [`README.md`](README.md): usage, build, and verification commands.
- [`VERIFICATION.md`](VERIFICATION.md): recorded verification results, script audit, and limitations.
- [Pinned upstream TOON specification](https://github.com/toon-format/spec/blob/07796958fad5af04b9436acbf570a351a890607c/SPEC.md): only the referenced layout/quoting rules; no claim of full upstream feature conformance.
