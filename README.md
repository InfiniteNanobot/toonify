# toonify

Ultra-fast, single-binary CLI filter that compresses JSON into [TOON](https://gitlab.com/your-group/toonify) for token-efficient LLM contexts and AI agents.

[![pipeline status](https://gitlab.com/your-group/toonify/badges/main/pipeline.svg)](https://gitlab.com/your-group/toonify/-/commits/main)

[![Latest Release](https://gitlab.com/your-group/toonify/-/badges/release.svg)](https://gitlab.com/your-group/toonify/-/releases)

[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green.svg)](#license)

`toonify` is a pipeline-native CLI filter designed to sit between REST API outputs and LLM prompt inputs. By transforming repetitive JSON object arrays into compact tabular TOON declarations (`[N]{fields}:`), it strips syntax redundancy and reduces token consumption by **30% to 60%**.

---

## 🚀 Quick Start

### 1. Unix Pipeline (Recommended for AI Agents & cURL)
```bash
curl -s "https://api.github.com/repos/rust-lang/rust/issues?per_page=3" | toonify
```

### 2. File Input
```bash
# Read a file and print TOON to stdout
toonify payload.json
```

### 3. Key Projection & Statistics
```bash
# Whitelist fields and print compression metrics to stderr
cat large_response.json | toonify --fields id,title,state --stats
```

---

## 💡 How It Compresses

### Input: JSON (`payload.json`)
```json
{
  "status": "ok",
  "users": [
    {"id": 101, "name": "Alice", "role": "admin"},
    {"id": 102, "name": "Bob", "role": "editor"},
    {"id": 103, "name": "Charlie", "role": "viewer"}
  ]
}
```

### Output: TOON
```text
status: ok
users[3]{id,name,role}:
  101,Alice,admin
  102,Bob,editor
  103,Charlie,viewer
```

*Repetitive keys (`"id"`, `"name"`, `"role"`), quotation marks, and curly braces are replaced by a single schema header, saving significant context tokens.*

---

## 🛠️ CLI Reference

```text
Usage: toonify [OPTIONS] [FILE]

Arguments:
  [FILE]  Path to input JSON file (reads from stdin if omitted)

Options:
  -r, --root <PATH>      Dot-notated path to the root JSON element to convert (e.g. "data.items")
  -f, --fields <FIELDS>  Comma-separated keys to retain in object arrays
  -i, --indent <NUM>     Indentation spaces [default: 2]
      --stats            Print compression stats (bytes and estimated token delta) to stderr
  -h, --help             Print help
  -V, --version          Print version
```

`--fields` projects each non-empty array of objects, including nested object arrays, before choosing its output form. It retains existing keys in the specified order without adding missing keys. Depending on the projected values, the array is emitted in tabular or list form. Objects that are not elements of an object array are not directly projected.

---

## 🤖 AI Agent Integration Guide

When using `toonify` within agentic workflows (e.g., Claude Code, Cursor, MCP Bash tools, LangChain Exec):

1. **Clean Pipelines:** `toonify` strictly emits the converted output to `stdout`. All diagnostic messages and `--stats` output go to `stderr`, preventing prompt pollution.
2. **Subtree Filtering:** When querying expansive APIs, use `--root` and `--fields` as needed to eliminate unwanted metadata before feeding the context to the model:
   ```bash
   gh api /orgs/my-org/repos | toonify --fields name,stargazers_count,forks_count
   ```
3. **Exit Code Conventions:**
   * `0`: Success.
   * `1`: Invalid arguments / file not found.
   * `2`: Malformed JSON input. Fallback or retry request.
   * `3`: Target `--root` path does not exist.
   * `4`: Failed to write TOON output to stdout.

---

## 📦 Installation

### Pre-built Binaries (GitLab Releases / Generic Packages)
Download the standalone executable directly from the GitLab Package Registry:

```bash
# Linux (x86_64)
curl -fsSL "https://gitlab.com/api/v4/projects/<PROJECT_ID>/packages/generic/toonify/v0.1.0/toonify-linux-amd64" -o /usr/local/bin/toonify
chmod +x /usr/local/bin/toonify

# macOS (Apple Silicon / aarch64)
curl -fsSL "https://gitlab.com/api/v4/projects/<PROJECT_ID>/packages/generic/toonify/v0.1.0/toonify-darwin-arm64" -o /usr/local/bin/toonify
chmod +x /usr/local/bin/toonify
```

### From Source
```bash
cargo install --path crates/toonify
```

---

## 📄 License
Dual-licensed under either of:
* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
* MIT license ([LICENSE-MIT](LICENSE-MIT))
