English | [日本語](README.ja.md)

# toonify

<img src="Gemini_Generated_Image_eifuiqeifuiqeifu.jpg" alt="toonify logo" width="320">

A dependency-free Rust CLI that converts one JSON value into deterministic [TOON](https://github.com/toon-format/spec) for compact LLM contexts and agent pipelines. Version 0.1.0 supports files, piped stdin, subtree selection, object-array projection, and byte/token statistics.

Uniform object arrays become tables with a single schema header. Savings depend on the input shape; the estimated token count is a byte-based heuristic, not a tokenizer measurement.

## Quick Start

```sh
cargo install --path crates/toonify --locked

curl -fsS 'https://api.github.com/repos/rust-lang/rust/issues?per_page=3' | toonify
toonify payload.json
toonify payload.json --root data.items --fields id,title,state --stats
```

Input:

```json
{"status":"ok","users":[{"id":101,"name":"Alice","role":"admin"},{"id":102,"name":"Bob","role":"editor"}]}
```

Output (no final newline):

```text
status: ok
users[2]{id,name,role}:
  101,Alice,admin
  102,Bob,editor
```

## CLI Reference

```text
Usage: toonify [OPTIONS] [FILE]

Arguments:
  [FILE]                JSON file (otherwise piped/redirected stdin)

Options:
  -r, --root <PATH>      Dot-separated object/array path
  -f, --fields <FIELDS>  Comma-separated object-array fields
  -i, --indent <NUM>     Spaces per level, 1..256 [default: 2]
      --stats           Print byte/token statistics to stderr
  -h, --help            Print help
  -V, --version         Print version
```

- A named file takes precedence over stdin. With neither a file nor piped/redirected stdin, usage is printed to stderr and the process exits 1 without waiting for terminal input.
- `--` ends option parsing. `-` is a literal filename, not stdin. Value options support `--root=data` and `-i4` as well as separate values. Duplicate options and extra files are rejected. Boolean short flags cannot be bundled.
- All arguments are validated before help/version or input access. For valid arguments, help takes precedence over version. Help/version print to stdout without reading input; conversion stdout contains only TOON.
- `--root` resolves against the original JSON. Objects use exact names, arrays use canonical indices (`0`, `1`, …; not `01`). `\.` and `\\` escape literal dots and backslashes. Empty path tokens select empty object keys: `--root ''` selects the empty-name member and `--root '.'` traverses two empty names.
- `--fields` recursively projects non-empty all-object arrays before choosing table or list form. Existing fields are retained in declared order; missing fields are not synthesized. Ordinary objects and mixed-array elements are not directly projected, but object arrays inside them are. Names are not trimmed. Empty/duplicate names are rejected; comma-containing names have no escape syntax.
- Output preserves ordinary object input order, uses comma-delimited UTF-8 with LF separators and no final newline, and retains exact decimal numbers rather than converting through floating point. `{}` succeeds with zero output bytes.
- JSON must be one complete UTF-8 value. Duplicate decoded names, trailing data, unpaired surrogates, and nesting beyond 128 arrays/objects are rejected even outside the selected subtree. There is no configured input-size or exponent-length cap; available memory still limits input.

## Errors and Statistics

| Exit | Meaning |
| --- | --- |
| 0 | Conversion completed, or help/version succeeded. |
| 1 | Invalid arguments, interactive stdin, or input open/read failure. |
| 2 | Invalid UTF-8/JSON, duplicate names, unpaired surrogates, or nesting limit. |
| 3 | Root path cannot be resolved. |
| 4 | Stdout write/flush failure or requested stats write failure. |

Usage, input, parse, and path errors produce no stdout bytes. Output errors may leave partial output; a pipe write is not atomic. Diagnostics go to stderr. Error precedence follows argument validation, input, parsing, path resolution, output, then stats; a diagnostic failure preserves the original error code.

`--stats` reports only after successful conversion and stdout flush:

```text
[toonify::stats]
  Raw Bytes:       12,450 B -> 4,820 B (-61.29%)
  Est. Tokens:     3,112 -> 1,205 (-61.29%) [heuristic: ~4 bytes/token]
  Elapsed Time:    1.42 ms
```

Input counts include JSON whitespace; output counts include UTF-8 TOON only. Tokens are each byte count divided by four, floored. Both percentages use the byte delta, rounded to two decimals with ties away from zero. Elapsed time covers reading through output flush, not the report. No stats are printed for failed conversions or help/version.

## Build and Verify

Rust is pinned to stable **1.100.0** in `rust-toolchain.toml` and CI; the package also declares 1.100.0 as its minimum supported Rust version. Rustup installs the pinned toolchain with rustfmt and Clippy automatically. No external Rust crates are needed.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python3 scripts/verify.py target/release/toonify
python3 scripts/benchmark.py target/release/toonify
```

Python 3.10+ is optional for the independent decimal oracle and Unix TTY/device checks. The benchmark requires Unix `wait4`; RSS is an upper bound that includes inherited pre-exec worker memory. It records input shapes, sizes, hashes, environment, and method. Warm launch measurements are not cold-cache latency guarantees. See [`PERFORMANCE.md`](PERFORMANCE.md) for the recorded baseline and limitations.

The native executable is `target/release/toonify` (`toonify.exe` on Windows). Build target artifacts with the appropriate Rust target and linker/SDK:

| Platform | Target |
| --- | --- |
| Linux x86_64, static | `x86_64-unknown-linux-musl` |
| Linux aarch64, static | `aarch64-unknown-linux-musl` |
| macOS Intel | `x86_64-apple-darwin` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --locked --target x86_64-unknown-linux-musl
```

Cross-compilation additionally requires a compatible linker. macOS builds require an Apple SDK, and MSVC builds require Windows build tools. Run the same tests on native target runners before publishing. The repository contains source and build instructions; it does not claim that prebuilt release artifacts have been published or all target platforms have been verified.

## Design and Specification

- [`SPEC.md`](SPEC.md): normative v0.1.0 behavior, including decisions on previously open questions.
- [`DESIGN.md`](DESIGN.md): implemented architecture, verification, and performance tradeoffs.
- [`VERIFICATION.md`](VERIFICATION.md): recorded CI evidence, external conformance results, and verification limits.
- Layout rules are pinned to TOON 4.4 commit `07796958fad5af04b9436acbf570a351a890607c`. Project exact-number rules take precedence; keyed tabular objects and a decoder are not included.

## License

The package declares `MIT OR Apache-2.0` licensing. Standalone license text files have not yet been added to this repository; confirm licensing materials before distributing release packages.
