English | [日本語](SPEC.ja.md)

# `toonify` CLI (v0.1.0) Detailed Requirements & Architecture Specification

This technical specification defines the functional, structural, and performance boundaries of `toonify` v0.1.0. It is authored for deterministic interpretation by both human engineers and autonomous AI agents.

---

## 1. System Input/Output & Lifecycle

### 1.1 Input Stream Resolution & TTY Detection
To prevent blocking hangs when executed in non-interactive agent loops or shell pipelines:

1. **Positional Argument (`[FILE]`):**
   * If provided, attempt to open and read from this path.
   * If file does not exist or lacks read permissions, abort immediately with exit code `1`.
2. **Standard Input (`stdin`):**
   * If `[FILE]` is omitted, inspect `stdin`.
   * If `stdin` is connected to a TTY (interactive terminal session), print usage information to `stderr` and exit with code `1`.
   * If `stdin` is piped or redirected, buffer/stream standard input into the JSON parser.

### 1.2 Process Exit Codes
Diagnostics, metrics, and error logs are strictly isolated to `stderr`. For conversions, `stdout` MUST NEVER contain non-TOON characters when exit code is `0`. Help and version are explicit exceptions: they print informational text to stdout and exit `0` without reading input.

| Exit Code | Identifier | Trigger Condition |
| :---: | :--- | :--- |
| `0` | `EXIT_SUCCESS` | Successful JSON parsing and TOON serialization. |
| `1` | `EXIT_USAGE_ERROR` | Unknown flag, invalid argument, input file open failure, or input read failure. |
| `2` | `EXIT_PARSE_ERROR` | Malformed JSON input (including non-whitespace data after the single JSON value), invalid UTF-8 sequence, duplicate member names in a JSON object, an unpaired surrogate in a JSON string or member name, or nesting deeper than 128 containers. |
| `3` | `EXIT_PATH_ERROR` | Target path specified by `--root` does not exist in JSON. |
| `4` | `EXIT_IO_ERROR` | Failure writing or flushing stdout (e.g. broken pipe or disk error), including help/version output, or failure writing a requested stats report to stderr. Stdout is the only serialized output destination in v0.1.0. |

---

### 1.3 CLI Validation and Failure Precedence

- Accept at most one file. `--` ends option parsing; `-` is a literal filename, not a stdin alias.
- Value options accept separate values, `--option=value`, and attached short values (`-i4`). Boolean short flags cannot be bundled. Repeated options (including aliases) are usage errors.
- `--indent` accepts ASCII decimal integers from 1 through 256, inclusive; the default is 2.
- Validate all arguments before opening input, even with help/version. For valid arguments, help takes precedence over version, and both bypass input. Unknown or invalid arguments still exit 1.
- Error precedence follows CLI validation, input opening/reading, complete JSON validation, root resolution, output serialization/flush, then optional stats writing. Preserve an existing error code if writing its diagnostic also fails.
- Finish whole-document validation and root resolution before writing TOON. No stdout bytes are emitted on usage, input, parse, or path errors. Output failures may leave partial bytes; atomic pipe writes are not guaranteed. Retry short writes and handle broken pipes as exit 4.
- The parser accepts at most 128 simultaneously nested arrays/objects; scalars do not add a level. There is no configured input-size, numeric coefficient, or exponent limit. Memory exhaustion remains an operating-system/runtime limitation, not a promise of unlimited resources.

---

## 2. Serialization Specification (`toon-core`)

The referenced upstream layout rules are pinned to [TOON 4.4, commit `07796958fad5af04b9436acbf570a351a890607c`](https://github.com/toon-format/spec/blob/07796958fad5af04b9436acbf570a351a890607c/SPEC.md). Explicit rules here override upstream optional behavior. Keyed tabular objects (§9.5) and numeric approximation/stringification are not enabled.

Output uses UTF-8 without BOM, comma as the document delimiter everywhere, LF between lines, no trailing spaces, and no final newline. Preserve array order and ordinary object member encounter order. Duplicate JSON member names are compared after escape decoding, without Unicode normalization, across the entire document, even outside the selected subtree.

### 2.1 Primitive Value Mapping

| JSON Type | Context | TOON Output | Constraints |
| :--- | :--- | :--- | :--- |
| **Null** | Key-Value / List | `null` | Lowercase literal. |
| **Null** | Tabular Cell | `null` | Lowercase literal. |
| **Boolean** | Any | `true` / `false` | Lowercase literal. |
| **Number** | Any | `123`, `45.67`, `1e-7` | Exact decimal value in canonical form defined below. |
| **String** (Unquoted) | Any | `active`, `user_1` | Allowed only when none of the value-quoting conditions in §2.1 applies. |
| **String** (Quoted) | Any | `"Hello, world\n"` | Wrapped in `"..."` and escaped according to the rules in §2.1. |

Numbers MUST preserve their exact decimal value without conversion to binary floating point. Normalize negative zero to `0` and remove insignificant leading and trailing zeros. For zero and values whose absolute value is in the range `1e-6` (inclusive) to `1e21` (exclusive), emit plain decimal notation without an exponent; omit the decimal point when no fractional digits remain. Outside that range, emit normalized scientific notation: one nonzero digit before the decimal point, no insignificant trailing fractional zeros, lowercase `e`, and an explicit sign on the exponent. The exponent MUST use the fewest decimal digits needed, without leading zeros. These rules preserve the exact decimal value; for example, `1.0` and `1e0` become `1`, `-0.00` becomes `0`, `0.000001` stays `0.000001`, `0.0000001` becomes `1e-7`, and `1000000000000000000000` becomes `1e+21`.

JSON strings and member names MUST represent Unicode scalar values. A valid escaped surrogate pair is decoded to its corresponding scalar value; an unpaired surrogate is a parse error (exit code `2`).

Quoted strings and keys MUST escape `\\` as `\\\\`, `"` as `\\"`, newline as `\\n`, carriage return as `\\r`, and tab as `\\t`. Other U+0000–U+001F control characters MUST use `\\uXXXX` with lowercase hexadecimal digits. All other Unicode scalar values MUST be emitted as UTF-8 without escaping.

#### String Value Quoting
A string value MUST be quoted if any of the following applies:

- It is empty, or has leading or trailing space or tab.
- It equals `true`, `false`, or `null`.
- It is numeric-like, matching `^[+-]?[0-9]+(?:\.[0-9]+)?(?:e[+-]?[0-9]+)?$` case-insensitively using ASCII digits.
- It contains `:`, `"`, `\\`, `[`, `]`, `{`, `}`, a U+0000–U+001F control character, or the active document delimiter.
- It starts with `-` or `#`.
- It is a root primitive starting with U+FEFF.

Otherwise it MUST be emitted without quotes. Unicode, emoji, and strings containing internal (non-leading/trailing) spaces MAY be unquoted when none of these conditions applies.

#### Key Quoting
Object keys and field names in table headers MUST be emitted without quotes only if they match:
```regex
^[A-Za-z_][A-Za-z0-9_.]*$
```
All other keys MUST be quoted and escaped according to the rules above. The string-value quoting rules do not apply to keys.

#### Object and Root Value Serialization
* Emit each non-empty object member as `key: value`; serialize object keys using the key-quoting rules above.
* Serialize nested objects as indented members one level below their parent.
* Emit a root scalar directly using the primitive value mapping above.
* Emit an empty object as an empty document at the root, `key:` as an object member, and `-` as a list item. A root empty object produces no stdout bytes and is a successful serialization.

### 2.2 Tabular Array Transformation (`[N]{...}:`)
Array nodes are evaluated using the following decision tree:

1. **Empty Array:**
   * For an object member, emit `key: []`.
   * For a root-level empty array, emit `[]`.
   * For an empty array as a list item, emit `- [0]:`.
2. **Primitive Arrays:** Emit a non-empty array of primitives inline as `key[N]: value1,value2,...`, or `[N]: value1,value2,...` at the root. Serialize each value using the primitive rules, including string quoting.
3. **Arrays of Primitive Arrays:** Emit a non-empty array whose elements are all primitive arrays as a list under `key[N]:` or the root header `[N]:`. Each item uses `- [M]: value1,value2,...`; an empty inner array uses `- [0]:`.
4. **Projection:** Apply `--fields`, if supplied, to each non-empty array whose elements are all objects before assessing its shape, as specified in §3.2.
5. **Tabular Assessment:** An array qualifies for tabular form only if every element is a non-empty object with the same set of keys, and every column is either:
   * **Uniform primitive:** every value is a primitive (string, number, boolean, or null); or
   * **Nested uniform:** every value is a non-empty object with the same set of keys, and every sub-column recursively meets one of these two conditions.
   Arrays containing empty objects, differing key sets, array-valued columns, empty-object columns, or columns mixing objects and primitives do not qualify. Follow [upstream TOON §9.3](https://github.com/toon-format/spec/blob/07796958fad5af04b9436acbf570a351a890607c/SPEC.md#93-arrays-of-objects--tabular-form) for tabular detection and the positional exception in §9.4 (using the pinned revision above). An array that is itself a list item cannot use tabular form; emit its keyless length header and recursive list items. A keyed array field of a list-item object may still use tabular form.
6. **Tabular Header and Rows:**
   * Emit `key[N]{col1,col2,...}:`, omitting `key` for a root array. Use the first object's member order for fields, including nested fields; represent a nested-uniform column as `column{subfields}` recursively.
   * Emit one row per object, indented one level below the header. Each row contains comma-separated primitive leaf values in depth-first header order. Emit null as `null` and an empty string as `""`.
7. **List Form for Non-Uniform Objects:**
   * When an object array does not qualify for tabular form, emit a list header and one item per element according to [upstream TOON §9.4 and §10](https://github.com/toon-format/spec/blob/07796958fad5af04b9436acbf570a351a890607c/SPEC.md#94-mixed-and-non-uniform-arrays--list-form). A non-empty object's first field appears on the hyphen line; an empty object is a bare `-`. If the hyphen is at depth `d`, the object's later fields stand at `d+1`; content opened by the first keyed field stands at `d+2`. A keyless array header on that hyphen line has its items at `d+1` instead.
   * For mixed arrays, primitive list items use the same string quoting rules as other contexts:
     ```text
     items[3]:
       - 1
       - two
       - status: active
     ```

---

## 3. Subtree & Projection Engine

### 3.1 Dot-Notation Subtree Traversal (`--root <PATH>`)
* Navigates nested objects and arrays using dot separators (e.g. `data.users.0.records`).
* Token resolution depends on the current node: on arrays, tokens matching `0|[1-9][0-9]*` resolve to zero-based indices; on objects, tokens (including integer tokens) resolve to exact key names.
* Within a path, `\.` represents a literal dot and `\\` represents a literal backslash in a key. Any other backslash escape is an invalid argument and terminates with `EXIT_USAGE_ERROR` (1).
* If an array index is invalid or out of range, or any segment in the path cannot be resolved, execution terminates with `EXIT_PATH_ERROR` (3). Arbitrarily large indices must not overflow or panic.
* Empty tokens refer to empty object keys. Empty `--root` selects the root object's empty-name member; `.` traverses two empty names. Leading/trailing/consecutive dots retain empty tokens. A trailing backslash is a usage error. Root resolution precedes projection.

### 3.2 Field Projection (`--fields <FIELDS>`)
* Accepts a comma-delimited list of field names.
* Field names are used exactly as provided; leading and trailing whitespace is not trimmed. Empty list elements and duplicate field names are invalid arguments and terminate with `EXIT_USAGE_ERROR` (1).
* Before array shape assessment, applies to each non-empty array whose elements are all objects, including such arrays nested within other values. In each element, retain only the declared keys that are present, in declared order; do not create missing keys or replace them with null.
* Apply the same rule recursively to object arrays retained within selected values. Ordinary objects outside object-array elements, and elements of mixed arrays, are not directly projected.
* The projected array may use tabular or list form according to §2.2.
* There is no field-name escape syntax: comma-containing or empty names cannot be requested with `--fields`. Dots and backslashes are literal field-name characters, not path syntax.

---

## 4. Observability & Metrics (`--stats`)

When `--stats` is present, the following summary is appended to `stderr` upon completion:

```text
[toonify::stats]
  Raw Bytes:       12,450 B -> 4,820 B (-61.29%)
  Est. Tokens:     3,112 -> 1,205 (-61.29%) [heuristic: ~4 bytes/token]
  Elapsed Time:    1.42 ms
```

`Raw Bytes` reports input bytes read followed by UTF-8 TOON bytes written to stdout; diagnostics are excluded. The percentage is `(output_bytes - input_bytes) / input_bytes * 100`, rounded to two decimal places. Each token estimate is the corresponding byte count divided by four and rounded down. `Elapsed Time` covers input reading through completion of TOON output and excludes writing the stats summary.

Emit stats only after a successful conversion and stdout flush; do not emit stats for help/version or any failed conversion. Both displayed percentages use the byte delta, not floored token deltas. Round percentages to nearest with ties away from zero, normalize rounded negative zero to `0.00%`, use ASCII comma grouping and `.` as decimal separator independent of locale. Elapsed milliseconds use two fractional digits from a monotonic clock. Empty root objects have nonzero JSON input bytes and output zero bytes, yielding `-100.00%`; zero-byte input fails parsing and has no stats.

---

## 5. Non-Functional & Performance Requirements

The performance thresholds below are provisional targets, not universal pass/fail guarantees. Any release performance report MUST include the measurement environment (CPU, OS, and build configuration), exact input size and structure, and measurement method.

1. **Startup Latency:** Cold start execution under 15ms on modern x86_64 / aarch64 hardware.
2. **Memory Footprint:** Peak RSS under 30MB when processing payloads up to 10MB.
3. **Deterministic Output:** Given identical input bytes and flag configurations, output MUST be bit-identical across architectures.
4. **Cross-Platform Compatibility:** Statically linked Linux binaries for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. macOS (`x86_64`, `aarch64`) and Windows (`x86_64`) binaries MUST be self-contained and require no separately installed application runtime; linking OS-provided system libraries is allowed.