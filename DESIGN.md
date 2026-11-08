English | [日本語](DESIGN.ja.md)

# toonify Design

## 1. Purpose and Status

This document describes a logical design derived from [`SPEC.md`](SPEC.md) and [`README.md`](README.md). It is a requirements-based design, not a description of implemented code: no implementation code exists yet. The terms **MUST** and **MUST NOT** restate requirements; proposed component boundaries do not prescribe a programming language, parser, or repository layout.

If this document and `SPEC.md` differ, `SPEC.md` is authoritative. Items that cannot be determined from those sources are listed in [Open Design Questions](#8-open-design-questions).

## 2. Scope and Constraints

### Goals

- Read one JSON value from a named file or piped/redirected stdin; reject interactive stdin when no file is given.
- Optionally select a subtree and project fields from object arrays before choosing their output form.
- Serialize the selected value as deterministic, compact TOON to stdout.
- Keep diagnostics and optional statistics on stderr.
- Return the specified exit code for usage, parse, path, and output errors.
- Target the latency, memory, deterministic-output, and platform constraints in `SPEC.md`.

### Out of scope for v0.1.0

- Writing serialized output to a named output file: stdout is the only output destination.
- Network access, API retrieval, or prompt construction; these are caller responsibilities.
- A TOON decoder or round-trip guarantee beyond the explicitly defined serialization rules.

## 3. Logical Architecture

The design is divided into small logical responsibilities. These are boundaries for reasoning and testing, not a requirement to create one module or package per item.

```text
CLI arguments
     |
     v
Input resolver -----> JSON parser / validator
                           |
                           v
                    Root selector
                           |
                           v
                    TOON serializer <----- fields, indent options
                           |
                           v
                    stdout writer

Input/output byte counts and elapsed time ------> stats reporter (stderr)
Usage/errors/diagnostics -----------------------> stderr
```

### 3.1 CLI and Input Resolver

The CLI layer parses `[FILE]` and the documented options: `-r` / `--root`, `-f` / `--fields`, `-i` / `--indent`, `--stats`, `-h` / `--help`, and `-V` / `--version`. Indentation defaults to two spaces. It validates arguments before starting conversion where practical.

The input resolver uses the positional file when supplied. Otherwise it checks whether stdin is a TTY: a TTY produces usage on stderr and exit code 1; piped or redirected stdin is passed to the parser. The selected input is counted in raw bytes for `--stats`.

The output destination is stdout only. The serializer's output is written there; a write failure returns exit code 4. Diagnostics and the stats summary are written to stderr.

### 3.2 JSON Parser and Validated Value

The parser consumes exactly one complete JSON value, allowing only JSON whitespace before or after it. Invalid UTF-8, malformed JSON, trailing non-whitespace data, duplicate member names in an object, and unpaired surrogates in strings or member names are parse errors (exit code 2). Valid escaped surrogate pairs decode to their corresponding Unicode scalar values.

The parsed representation must retain enough information to satisfy serialization:

- JSON value kinds, including null, booleans, numbers, strings, arrays, and objects.
- Exact decimal number values, without conversion through binary floating point.
- Object member names and values, with the member ordering needed by the deterministic ordering rules.
- String content decoded from JSON escapes, while preserving Unicode scalar values.

The concrete parser and in-memory representation are implementation choices. Their resource use must be evaluated against the 10 MB input / 30 MB peak RSS target.

### 3.3 Root Selector

If `--root` is supplied, the selector splits and resolves the path through the parsed value. At an object, each token is an exact member name, including numeric tokens. At an array, only canonical non-negative decimal indices (`0` or a nonzero digit followed by digits) are accepted. `\.` and `\\` represent literal dot and backslash in a token; other backslash escapes are usage errors (exit code 1). A missing member, invalid array index, or out-of-range index is a path error (exit code 3).

Without `--root`, the complete parsed value is selected. The selector does not mutate the source value.

### 3.4 Field Projection

`--fields` is parsed as an exact comma-delimited sequence. Names are not trimmed; empty entries and duplicate names are usage errors (exit code 1). Before assessing an object array's shape, project each element to the specified members that exist, in the specified order; do not create missing members. Apply the same rule recursively to retained nested object arrays.

Projection applies to non-empty arrays whose elements are all objects, whether their projected form is tabular or a list. It does not directly project ordinary objects outside object-array elements or elements of mixed arrays.

### 3.5 TOON Serializer

The serializer walks the selected JSON value and emits UTF-8 TOON. It receives the indentation setting and optional field list and does not write diagnostics.

The serialization rules include:

- Emit object members as `key: value`, indent nested objects one level, and emit a root scalar directly. Emit an empty object as an empty document at the root, `key:` as an object member, and `-` as a list item; an empty root object is a successful serialization with no stdout bytes.
- Emit an empty array as `key: []` for an object member, `[]` at the root, and `- [0]:` as a list item.
- Emit a non-empty primitive array inline as `key[N]: value1,value2,...`, omitting the key at the root. Emit an array of primitive arrays as list items under a length header, with each inner array inline after `- [M]:`.
- Assess object arrays after projection. Use tabular form only for non-empty objects with identical key sets and columns that are uniformly primitive or recursively nested-uniform objects, subject to the upstream positional exception. Otherwise use list form.
- Emit tabular arrays using `key[N]{columns}:`; omit the key for a root array. Nested-uniform objects use nested field groups; rows contain primitive leaves in depth-first header order, separated by commas and indented one level. Emit null as `null` and an empty string as `""`.
- Emit non-uniform object arrays as list items according to upstream TOON §9.4 and §10. Apply the same string quoting rules to list items as elsewhere. Other array layouts remain subject to the project specification.
- Quote string values according to the upstream value-quoting conditions, including the active document delimiter; quote object keys and table field names according to the separate upstream key-identifier pattern.
- Escape quoted strings and keys according to upstream TOON §7.1, and normalize numbers to the exact canonical decimal form defined in `SPEC.md`, using exponent notation outside the specified magnitude range.

No sorting, delimiter selection, or implicit fallback beyond the rules above is introduced by this design. Where the specification does not define the exact layout, that behavior remains an open question rather than an implementation assumption.

### 3.6 Output, Errors, and Statistics

The conversion pipeline reports failures using the exit-code mapping in `SPEC.md`:

| Code | Responsibility |
| --- | --- |
| 0 | Parsing and serialization completed successfully. |
| 1 | CLI argument error, unknown flag, input file open failure, or invalid `--root` escape. |
| 2 | Invalid UTF-8, malformed/incomplete JSON, trailing data, duplicate object member, or unpaired surrogate in a string or member name. |
| 3 | `--root` cannot resolve a member or array index. |
| 4 | Writing serialized output to stdout failed. |

When enabled, stats are reported to stderr after conversion. Input bytes and UTF-8 TOON bytes are counted separately. The percentage is `(output - input) / input * 100`, rounded to two decimal places; estimated tokens are each byte count divided by four and rounded down. Elapsed time spans input reading through completion of TOON output and excludes the stats report itself.

The exact diagnostic wording, whether stats are printed after a failure, how partial stdout writes are handled, and the zero-input percentage are not specified.

## 4. Determinism

For identical input bytes and flag values, output must be byte-identical across supported architectures. Achieving that requires:

- Exact decimal processing, deterministic exponent formatting, and explicit string escaping, independent of host floating-point formatting and locale.
- Stable object-member and table-column ordering.
- Stable UTF-8 encoding, newline, indentation, and delimiter behavior.
- No architecture-dependent iteration order or platform-specific formatting in serialized output.

`SPEC.md` defines table-column order from the first projected object, but does not fully define ordering of ordinary object members or the source ordering guarantee of the JSON parser. Those details must be resolved before claiming full conformance.

Recommended resolution: preserve ordinary object members in input order and require an order-preserving parser. This makes output stable for identical input bytes without introducing a sorting rule; adopting this recommendation requires a corresponding decision in `SPEC.md`.

## 5. Failure and Output Invariants

- Successful stdout contains only TOON bytes; diagnostics and metrics are isolated to stderr.
- Input, parse, and root-selection errors must not be reported as successful serialization.
- An output error is exit code 4. The spec does not guarantee that stdout remains empty or that output can be rolled back after a partial write.
- A failed input-file read after a successful open, or a stdin read failure, has no explicit exit-code mapping yet.
- The pipeline must not silently replace invalid or unavailable values with success-shaped output.

## 6. Performance and Portability

The current performance numbers are provisional targets. Release measurements must identify CPU, OS, build configuration, exact input size and structure, and measurement method.

The stated goals are cold start under 15 ms, peak RSS under 30 MB for inputs up to 10 MB, and identical output across architectures. The platform targets are statically linked Linux binaries for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`, plus self-contained macOS (`x86_64`, `aarch64`) and Windows (`x86_64`) binaries that may link OS-provided system libraries.

The architecture deliberately leaves parser choice and whole-input buffering versus streaming open. These choices must be benchmarked together: streaming can reduce input buffering, while tabular column discovery and deterministic serialization may require retaining parsed data or delaying output.

## 7. Verification Strategy

Before release, tests should be derived from the requirements and cover:

- Input source selection, TTY behavior, argument validation, short options, the two-space default indentation, and each exit code.
- Valid and invalid UTF-8/JSON, duplicate keys, trailing data, valid surrogate pairs, and unpaired surrogates in strings and member names.
- Root traversal through objects and arrays, escaped path characters, invalid indices, and missing paths.
- Primitive formatting, value and key quoting/escaping (including delimiter-sensitive quoting and control characters), exact number normalization at `1e-6` and `1e21` boundaries and beyond, nested objects, empty values, tabular arrays, projection order, and mixed arrays, including string quoting in mixed arrays. Cover primitive arrays at the root and as object members, arrays of primitive arrays including empty inner arrays, nested-uniform columns, null cells, non-uniform key sets, array-valued columns, empty objects at the root, as object members, and as list items, and missing projected fields. Cover empty arrays at the root, as object members, and as list items.
- Stdout/stderr separation, output write errors, and stats calculations including edge cases.
- Golden output equality on every supported architecture.
- Performance measurements using recorded and reproducible workloads.

There is no implementation or test suite yet, so this strategy is a design recommendation and has not been executed.

## 8. Open Design Questions

The following decisions are not settled by `SPEC.md` and `README.md`; they should be resolved before implementation depends on them.

1. **CLI argument details:** Are extra positional arguments rejected? What values/range are valid for `--indent`? What do help/version do when combined with invalid options? These behaviors should be specified before implementation relies on them.
2. **Input read failures:** Which exit code applies if a file opens but reading it fails, or stdin returns an I/O error? `SPEC.md` currently assigns no code for these failures.
3. **JSON ordering:** Must ordinary object members preserve input order? Is object order part of deterministic output, or should members be sorted? How should a parser expose this order?
4. **Nested value layout:** How are arrays/objects rendered as object member values and list items beyond the specified empty-array, empty-object, primitive-array, and object-array cases, particularly objects in mixed arrays? `SPEC.md` gives a list example but does not fully define these compound-value layouts.
5. **Table header quoting:** How are column names represented when they contain table-header delimiters? The output rules for empty objects and missing projected fields follow the list-form and projection rules above.
6. **Path syntax:** What do empty `--root`, `"."`, leading/trailing dots, or empty object keys mean? How are trailing or consecutive separators interpreted?
7. **Projection syntax:** How can a field name containing a comma be expressed, if it is supported at all?
8. **Failure output:** Are partial TOON bytes allowed on stdout after a late serialization/write failure? Is atomic output required despite stdout being the only destination?
9. **Stats edge cases:** Are stats emitted on failed conversions? A zero-byte input cannot be a valid JSON value, so the percentage edge case matters only if stats are emitted after a failed parse. What exact rounding rule and locale-independent number formatting are required?

## 9. References

- [`SPEC.md`](SPEC.md): normative v0.1.0 requirements.
- [`README.md`](README.md): user-facing CLI examples and installation guidance.
- [Upstream TOON specification](https://github.com/toon-format/spec/blob/main/SPEC.md): table and list form rules referenced by `SPEC.md`.
