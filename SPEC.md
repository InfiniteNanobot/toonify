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
Diagnostics, metrics, and error logs are strictly isolated to `stderr`. `stdout` MUST NEVER contain non-TOON characters when exit code is `0`.

| Exit Code | Identifier | Trigger Condition |
| :---: | :--- | :--- |
| `0` | `EXIT_SUCCESS` | Successful JSON parsing and TOON serialization. |
| `1` | `EXIT_USAGE_ERROR` | Unknown flag, invalid argument, or input file not found. |
| `2` | `EXIT_PARSE_ERROR` | Malformed JSON input (including non-whitespace data after the single JSON value), invalid UTF-8 sequence, or duplicate member names in a JSON object. |
| `3` | `EXIT_PATH_ERROR` | Target path specified by `--root` does not exist in JSON. |
| `4` | `EXIT_IO_ERROR` | Failure writing serialized TOON output to stdout (e.g. broken pipe or disk error). Stdout is the only output destination in v0.1.0. |

---

## 2. Serialization Specification (`toon-core`)

### 2.1 Primitive Value Mapping

| JSON Type | Context | TOON Output | Constraints |
| :--- | :--- | :--- | :--- |
| **Null** | Key-Value / List | `null` | Lowercase literal. |
| **Null** | Tabular Cell | *(empty string)* | Output as empty field (e.g., `1,,true`). |
| **Boolean** | Any | `true` / `false` | Lowercase literal. |
| **Number** | Any | `123`, `45.67` | Exact decimal value in normalized, non-exponent form. |
| **String** (Unquoted) | Any | `active`, `user_1` | Allowed if matching unquoted regex pattern. |
| **String** (Quoted) | Any | `"Hello, world\n"` | Wrapped in `"..."` with quotes and backslashes escaped. |

Numbers MUST preserve their exact decimal value without conversion to floating point. Expand exponent notation, remove insignificant leading integer zeros and trailing fractional zeros, omit a decimal point when no fractional digits remain, and normalize negative zero to `0` (e.g. `1.0` and `1e0` become `1`; `-0.00` becomes `0`).

Quoted strings MUST escape `"` as `\"` and `\` as `\\`. Use JSON's short escape forms for newline, carriage return, tab, backspace, and form feed. Other U+0000–U+001F control characters MUST use `\u00XX` with uppercase hexadecimal digits. All other Unicode characters MUST be emitted as UTF-8 without escaping.

#### Unquoted Identifier Rule
A string MUST be emitted without quotes if and only if it matches:
```regex
^[a-zA-Z0-9_\-\./@]+$
```
If the string contains spaces, commas (`,`), colons (`:`), quotes (`"`), brackets (`[`/`]`), braces (`{`/`}`), or equals keywords (`true`, `false`, `null`), it MUST be enclosed in double quotes.
Strings that match the JSON number grammar, or exactly equal `true`, `false`, or `null`, MUST also be enclosed in double quotes, even if they match the unquoted identifier pattern.

#### Object and Root Value Serialization
* Emit each non-empty object member as `key: value`; serialize object keys using the string quoting rules above.
* Serialize nested objects as indented members one level below their parent.
* Emit a root scalar directly using the primitive value mapping above.
* Emit an empty object as `{}`.

### 2.2 Tabular Array Transformation (`[N]{...}:`)
Array nodes are evaluated using the following decision tree:

1. **Empty Array:**
   * Emit `key[0]:`.
   * For a root-level empty array, emit `[]`.
2. **Homogeneity Assessment:**
   * If all items are JSON objects (key-value maps), qualify for tabular representation.
   * If the array contains primitives or mixed types, fallback to YAML-like list items:
     ```text
     items[3]:
       - 1
       - "two"
       - status: active
     ```
3. **Column Key Resolution:**
   * **When `--fields` is provided:** Strictly use the given keys in declared order.
   * **When `--fields` is omitted:** Traverse elements in index order; preserve the first-seen insertion order of all unique keys across elements.
4. **Header Declaration:**
   * Output `key[N]{col1,col2,...}:` indented according to tree depth.
   * For a root-level array, omit `key`, yielding `[N]{col1,col2,...}:` for an object array or `[N]:` followed by list items for a mixed array.
5. **Row Serialization:**
   * Each row is indented by `depth + indent_size`.
   * Values are serialized as comma-separated values matching column positions.
   * If a key is missing or `null` in an element, emit an empty value (e.g., `val1,,val3`).
   * An empty string MUST be emitted as `""` to distinguish it from an empty cell.

---

## 3. Subtree & Projection Engine

### 3.1 Dot-Notation Subtree Traversal (`--root <PATH>`)
* Navigates nested objects and arrays using dot separators (e.g. `data.users.0.records`).
* Token resolution depends on the current node: on arrays, tokens matching `0|[1-9][0-9]*` resolve to zero-based indices; on objects, tokens (including integer tokens) resolve to exact key names.
* Within a path, `\.` represents a literal dot and `\\` represents a literal backslash in a key. Any other backslash escape is an invalid argument and terminates with `EXIT_USAGE_ERROR` (1).
* If an array index is invalid or out of range, or any segment in the path cannot be resolved, execution terminates with `EXIT_PATH_ERROR` (3).

### 3.2 Field Projection (`--fields <FIELDS>`)
* Accepts a comma-delimited list of field names.
* Field names are used exactly as provided; leading and trailing whitespace is not trimmed. Empty list elements and duplicate field names are invalid arguments and terminate with `EXIT_USAGE_ERROR` (1).
* Drops all undeclared keys from tabular arrays during serialization.
* Does not alter scalar keys outside of tabular arrays.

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

---

## 5. Non-Functional & Performance Requirements

The performance thresholds below are provisional targets, not universal pass/fail guarantees. Any release performance report MUST include the measurement environment (CPU, OS, and build configuration), exact input size and structure, and measurement method.

1. **Startup Latency:** Cold start execution under 15ms on modern x86_64 / aarch64 hardware.
2. **Memory Footprint:** Peak RSS under 30MB when processing payloads up to 10MB.
3. **Deterministic Output:** Given identical input bytes and flag configurations, output MUST be bit-identical across architectures.
4. **Cross-Platform Compatibility:** Statically linked Linux binaries for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. macOS (`x86_64`, `aarch64`) and Windows (`x86_64`) binaries MUST be self-contained and require no separately installed application runtime; linking OS-provided system libraries is allowed.