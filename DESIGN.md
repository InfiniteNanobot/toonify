English | [日本語](DESIGN.ja.md)

# toonify Design

## 1. Purpose and Status

This document describes a logical design derived from [`SPEC.md`](SPEC.md) and [`README.md`](README.md). It is a requirements-based design, not a description of implemented code: no implementation code exists yet. The terms **MUST** and **MUST NOT** restate requirements; proposed component boundaries do not prescribe a programming language, parser, or repository layout.

If this document and `SPEC.md` differ, `SPEC.md` is authoritative. Explicit project rules take precedence over upstream defaults and optional behavior; an upstream reference does not import unrelated features. In particular, do not add upstream keyed tabular objects, numeric approximation, or lossless stringification in place of the project's exact numeric serialization. Items that cannot be determined from those sources are listed in [Open Design Questions](#8-open-design-questions).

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

Detect duplicate member names after JSON escape decoding within each object: `{"a":1,"\u0061":2}` is invalid, even if that object would later be excluded by selection or projection. Do not apply Unicode normalization when comparing decoded names.

The concrete parser and in-memory representation are implementation choices. Their resource use must be evaluated against the 10 MB input / 30 MB peak RSS target. Keep decimal coefficients and exponents exact without expanding huge exponents into zero-filled strings; input size alone does not bound the mathematical magnitude of a valid JSON number. Likewise, compare an array-index token against the array length without host-integer overflow; a large canonical index is a path error, not a panic or a usage error.

### 3.3 Root Selector

If `--root` is supplied, the selector splits and resolves the path through the parsed value. At an object, each token is an exact member name, including numeric tokens. At an array, only canonical non-negative decimal indices (`0` or a nonzero digit followed by digits) are accepted. `\.` and `\\` represent literal dot and backslash in a token; other backslash escapes are usage errors (exit code 1). A missing member, invalid array index, out-of-range index, or attempt to traverse a scalar is a path error (exit code 3). Path tokenization edge cases remain open (section 8).

Without `--root`, the complete parsed value is selected. The selector does not mutate the source value.

### 3.4 Field Projection

`--fields` is parsed as an exact comma-delimited sequence. Names are not trimmed; empty entries and duplicate names are usage errors (exit code 1). Before assessing an object array's shape, project each element to the specified members that exist, in the specified order; do not create missing members. Apply the same rule recursively to retained nested object arrays.

Projection applies to non-empty arrays whose elements are all objects, whether their projected form is tabular or a list. It does not directly project ordinary objects outside object-array elements or elements of mixed arrays. Traversal still reaches object arrays nested inside those values; values removed by projection are not visited. Selection precedes projection, so paths are resolved against the original JSON.

### 3.5 TOON Serializer

The serializer walks the selected JSON value and emits UTF-8 TOON. It receives the indentation setting and optional field list and does not write diagnostics.

The serialization rules include:

- Emit object members as `key: value`, indent nested objects one level, and emit a root scalar directly. Emit an empty object as an empty document at the root, `key:` as an object member, and `-` as a list item; an empty root object is a successful serialization with no stdout bytes.
- Emit an empty array as `key: []` for an object member, `[]` at the root, and `- [0]:` as a list item.
- Emit a non-empty primitive array inline as `key[N]: value1,value2,...`, omitting the key at the root. Emit an array of primitive arrays as list items under a length header, with each inner array inline after `- [M]:`.
- Assess object arrays after projection. Tabular eligibility requires non-empty objects with identical key sets and columns that are uniformly primitive or recursively nested-uniform objects; array-valued and empty-object columns disqualify a table. Upstream §9.4 requires a non-primitive array that is itself a list item to use a keyless length header and recursive list form, even if its elements otherwise qualify for a table. This exception does not disqualify a keyed array field of a list-item object. This interpretation follows the reviewed upstream draft; its revision still needs pinning (section 8).
- Emit tabular arrays using `key[N]{columns}:`; omit the key for a root array. Nested-uniform objects use nested field groups; rows contain primitive leaves in depth-first header order, separated by commas and indented one level. Emit null as `null` and an empty string as `""`.
- Emit non-uniform object arrays and mixed arrays as list items according to upstream TOON §9.4 and §10. For a non-empty object, put its first field on the hyphen line. If the hyphen is at depth `d`, subsequent fields stand at `d+1` and content opened by the first keyed field stands at `d+2`. In contrast, a keyless array header on that hyphen line has its items at `d+1`. Apply the same string quoting rules to list items as elsewhere.
- Quote string values and keys using the explicit rules in `SPEC.md` §2.1. In table headers, encode field names separately from structural commas and braces; delimiter characters inside quoted names are not structure. A dot in a serialized key remains literal, not a root-path separator.
- Escape quoted strings and keys using `SPEC.md` §2.1, and normalize numbers to its exact canonical decimal form, using exponent notation outside the specified magnitude range. Upstream optional numeric fallbacks are not permitted by these project rules.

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

When enabled, stats are reported to stderr upon completion; whether failure counts as completion is unresolved. Input bytes read and UTF-8 TOON bytes written to stdout are counted separately. The percentage is `(output - input) / input * 100`, rounded to two decimal places; estimated tokens are each byte count divided by four and rounded down. Elapsed time spans input reading through completion of TOON output and excludes the stats report itself.

The exact diagnostic wording, failure-time stats, partial-write policy, and zero-input percentage are not specified. The example's token percentage repeats the byte percentage even though token counts are independently floored; its intended calculation is unresolved (section 8).

### 3.7 Validation and Write Lifecycle

The logical pipeline validates the entire JSON document, not just the selected subtree. Streaming is an implementation option, not permission to skip invalid trailing data, duplicate names, or malformed values outside the selected subtree. CLI syntax validation is separate from path resolution: an invalid escape is a usage error even though a well-formed but unresolved path is a path error. Precedence when several failures coexist still needs specification.

Recommended output policy: finish input validation and root resolution before emitting TOON; this avoids partial successful-looking output for those errors without requiring a complete output buffer. A writer can then emit incrementally. Count only bytes actually accepted by stdout. Retry short writes until all bytes are accepted or an error occurs; treat unrecoverable write errors, buffered flush failures, and broken pipes as write failures rather than successful completion. A successful conversion requires completion of all pending stdout writes, not merely serializer traversal. Platform signal handling must make broken pipes observable as exit code 4 rather than an unexamined default signal termination. These are writer requirements, not an atomic-output guarantee.

## 4. Determinism

For identical input bytes and flag values, output must be byte-identical across supported architectures. Achieving that requires:

- Exact decimal processing, deterministic exponent formatting, and explicit string escaping, independent of host floating-point formatting and locale.
- Stable object-member and table-column ordering.
- Stable UTF-8 encoding, newline, indentation, and delimiter behavior; the exact newline and delimiter choices still need specification.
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
- Performance measurements using recorded and reproducible workloads, including many tiny members, deeply nested structures, long escaped strings, and large numeric exponents, rather than input byte size alone.

The following requirement-derived cases make key distinctions explicit. They are acceptance criteria, not executed tests; golden bytes for cases involving unresolved framing must wait for section 8 decisions.

| Input / options | Expected behavior | Basis |
| --- | --- | --- |
| `{"a":1,"\u0061":2}` | Parse error 2 after decoding names. | `SPEC.md` §1.2 |
| `{"keep":1,"drop":{"x":1,"x":2}}`, `--root keep` | Parse error 2; selection does not bypass document validation. | `SPEC.md` §1.2, §3.1 |
| `[{"id":1},{"name":"A"}]`, `--fields id` | Project to `[{"id":1},{}]`; list form, no synthesized null. | `SPEC.md` §2.2, §3.2 |
| `[{"a":1,"b":2},{"b":3,"a":4}]` | Header order `a,b`; second row cells `4,3`. | `SPEC.md` §2.2 |
| `[[{"id":1},{"id":2}]]` | Outer and inner list headers; no keyless tabular header on a hyphen line. | Referenced upstream §9.4 |
| `[{"rows":[{"id":1},{"id":2}]}]` | Outer list form; keyed first field `rows[2]{id}:` with rows two levels below the hyphen. | `SPEC.md` §2.2; referenced upstream §10 |
| `[0]`, `--root 999999999999999999999999999999` | Path error 3 without integer overflow. | `SPEC.md` §3.1 |
| `{}`, `--stats` | Zero stdout bytes; byte percentage `-100.00%`, not a zero-input division. | `SPEC.md` §2.1, §4 |

Review lesson: distinguish an explicit project override, a rule already supplied by a referenced upstream section, and a genuinely missing decision before marking behavior unspecified. Pin the upstream revision before treating draft-derived layouts as release goldens.

There is no implementation or test suite yet, so this strategy is a design recommendation and has not been executed.

## 8. Open Design Questions

The following decisions are not settled by `SPEC.md` and `README.md`; they should be resolved before implementation depends on them.

1. **CLI argument details:** Are extra positional arguments rejected? What values/range are valid for `--indent`? What do help/version do when combined with invalid options? These behaviors should be specified before implementation relies on them.
2. **Input read failures:** Which exit code applies if a file opens but reading it fails, or stdin returns an I/O error? `SPEC.md` currently assigns no code for these failures.
3. **JSON ordering:** Must ordinary object members preserve input order? Is object order part of deterministic output, or should members be sorted? How should a parser expose this order?
4. **Nested value layout baseline:** The referenced upstream §9.4 and §10 supply compound list layouts and depth rules, summarized in section 3.5. Confirm these against the revision selected for release rather than inventing a fallback or treating all mixed-object layouts as unspecified.
5. **Table header compatibility:** Quoting is already defined by `SPEC.md` §2.1 and the reviewed upstream §6/§7; it is not a missing syntax rule. Include quoted commas, braces, quotes, backslashes, and empty names in header compatibility tests against the pinned upstream revision.
6. **Path syntax:** What do empty `--root`, `"."`, leading/trailing dots, or empty object keys mean? How are trailing or consecutive separators interpreted?
7. **Projection syntax:** How can a field name containing a comma be expressed, if it is supported at all?
8. **Failure output:** What output is permitted before parse or path validation completes, and after a late failure? Buffering cannot guarantee atomic writes to a pipe: a write may partially succeed before failing. Specify the guarantee and error precedence, including simultaneous stderr and stdout failures.
9. **Stats edge cases:** Are stats emitted on failed conversions? A zero-byte input cannot be a valid JSON value, so the percentage edge case matters only if stats are emitted after a failed parse. What rounding rule and locale-independent formatting are required? Is the displayed token percentage calculated from floored token counts or copied from the byte percentage? These differ for small inputs, and a floored input token count can be zero.
10. **Upstream revision:** Pin a commit or version for the referenced upstream sections and record project overrides. The reviewed draft defines the positional exception (section 3.5), but a mutable `main` URL cannot establish stable release conformance. Do not import unrelated upstream additions such as keyed tabular objects.
11. **Document framing:** Explicitly adopt a fixed comma document delimiter, LF line separators, and no final newline as a recommended baseline matching the reviewed upstream defaults and examples. `SPEC.md` does not explicitly adopt the full upstream framing rules; confirm them there before freezing golden bytes. Preserve the explicitly zero-byte empty root object.
12. **Limits and failure classification:** Specify any depth, numeric-domain, or allocation limits and their exit codes. The 10 MB / 30 MB figures are performance targets, not an input-size cap or permission to approximate numbers, truncate data, or reject valid values silently. Help/version output streams and exit status also need an explicit exception or clarification to the conversion-only stdout invariant.

## 9. References

- [`SPEC.md`](SPEC.md): normative v0.1.0 requirements.
- [`README.md`](README.md): user-facing CLI examples and installation guidance.
- [Upstream TOON specification](https://github.com/toon-format/spec/blob/main/SPEC.md): table and list form rules referenced by `SPEC.md`. The reviewed `main` document identifies itself as version 4.4, Working Draft; this is an informational review baseline, not a pinned dependency or a claim of full upstream conformance.
