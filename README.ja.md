[English](README.md) | 日本語

# toonify

<img src="Gemini_Generated_Image_eifuiqeifuiqeifu.jpg" alt="toonify のロゴ" width="320">

単一のJSON値を決定的な[TOON](https://github.com/toon-format/spec)へ変換し、LLMコンテキストやエージェントのパイプラインをコンパクトにする、外部依存なしのRust製CLIです。v0.1.0は、ファイル、パイプ入力、部分木選択、オブジェクト配列の射影、バイト／トークン統計に対応します。

一様なオブジェクト配列を、スキーマヘッダーが1つの表に変換します。削減効果は入力構造によって変わり、推定トークン数はバイト数ベースの概算であって実際のトークナイザーの測定ではありません。

## クイックスタート

```sh
cargo install --path crates/toonify --locked

curl -fsS 'https://api.github.com/repos/rust-lang/rust/issues?per_page=3' | toonify
toonify payload.json
toonify payload.json --root data.items --fields id,title,state --stats
```

入力：

```json
{"status":"ok","users":[{"id":101,"name":"Alice","role":"admin"},{"id":102,"name":"Bob","role":"editor"}]}
```

出力（末尾改行なし）：

```text
status: ok
users[2]{id,name,role}:
  101,Alice,admin
  102,Bob,editor
```

## CLIリファレンス

```text
Usage: toonify [OPTIONS] [FILE]

Arguments:
  [FILE]                JSONファイル（省略時はパイプ／リダイレクトされたstdin）

Options:
  -r, --root <PATH>      ドット区切りのオブジェクト／配列パス
  -f, --fields <FIELDS>  オブジェクト配列の保持キー（カンマ区切り）
  -i, --indent <NUM>     1階層のスペース数、1〜256 [既定値: 2]
      --stats           バイト／トークン統計をstderrへ出力
  -h, --help            ヘルプ表示
  -V, --version         バージョン表示
```

- ファイル指定をstdinより優先します。どちらもなくstdinが端末なら、入力待ちをせずstderrに使用法を出して終了コード1とします。
- `--` でオプション解析を終えます。`-` はstdinではなくファイル名です。値は分離指定のほか `--root=data`、`-i4` を使えます。重複オプションと複数ファイルは拒否します。値なし短縮フラグの束ね指定はできません。
- ヘルプ／バージョンや入力アクセス前に全引数を検証します。有効な引数ならヘルプをバージョンより優先します。両者は入力を読まずstdoutへ表示します。変換時のstdoutにはTOONだけを出します。
- `--root` は元のJSONで解決します。オブジェクトは完全一致の名前、配列は正規形のインデックス（`0`、`1`、…、`01` は不可）です。`\.` と `\\` はリテラルのドットとバックスラッシュです。空トークンは空キーで、`--root ''` は空名メンバー、`--root '.'` は空名を2回たどります。
- `--fields` は空でない全オブジェクト配列に再帰適用し、表／リスト判定前に既存キーを指定順に保持します。欠落キーは作りません。通常のオブジェクトや混在配列の要素には直接射影しませんが、その内部のオブジェクト配列には適用します。trimせず、空名と重複名は拒否します。カンマを含む名前のエスケープ構文はありません。
- 通常のオブジェクトは入力順を保持し、カンマ区切りUTF-8、LF行区切り、末尾改行なしで出力します。十進数値は浮動小数点変換せず正確に保持します。`{}` は0バイト出力の成功です。
- 完全なUTF-8のJSON値を1つだけ受け付けます。復号後の重複名、末尾データ、孤立サロゲート、128配列／オブジェクトを超えるネストは、選択外でも拒否します。入力サイズと指数長の設定上限はありませんが、利用可能メモリの制約はあります。

## エラーと統計

| 終了コード | 意味 |
| --- | --- |
| 0 | 変換完了、またはヘルプ／バージョン成功。 |
| 1 | 不正な引数、対話的stdin、入力のオープン／読み取り失敗。 |
| 2 | 不正なUTF-8／JSON、重複名、孤立サロゲート、ネスト上限。 |
| 3 | ルートパスを解決できない。 |
| 4 | stdout書き込み／フラッシュ失敗、要求された統計の書き込み失敗。 |

使用法、入力、パース、パスのエラーではstdoutは空です。出力失敗では部分出力が残り得ます。パイプ書き込みは原子的ではありません。診断はstderrに出します。優先順位は引数検証、入力、パース、パス解決、出力、統計の順で、診断失敗では元のエラーコードを維持します。

`--stats` は変換とstdoutフラッシュの成功後だけ出します。

```text
[toonify::stats]
  Raw Bytes:       12,450 B -> 4,820 B (-61.29%)
  Est. Tokens:     3,112 -> 1,205 (-61.29%) [heuristic: ~4 bytes/token]
  Elapsed Time:    1.42 ms
```

入力はJSON空白を含み、出力はUTF-8のTOONだけを数えます。トークン数は各バイト数を4で割って切り捨てます。両行の割合はバイト数の差から算出し、小数点以下2桁へ丸め、中間ならゼロから遠い側にします。時間は読み取りからフラッシュまでで、統計の出力自体を除きます。変換失敗時、ヘルプ／バージョンでは統計を出しません。

## ビルドと検証

`rust-toolchain.toml` とCIでRustの安定版 **1.100.0** に固定しています。パッケージの最小対応Rustバージョンも1.100.0です。Rustupは固定したツールチェーンとrustfmt・Clippyを自動でインストールします。外部Rustクレートは不要です。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python3 scripts/verify.py target/release/toonify
python3 scripts/benchmark.py target/release/toonify
```

Python 3.10以降は独立した十進数オラクルとUnixのTTY／デバイス検証用で、任意です。ベンチマークはUnixの `wait4` が必要です。RSSはexec前に継承したワーカーのメモリも含む上限値です。入力構造、サイズ、ハッシュ、環境、方法を記録します。ウォーム起動はコールドキャッシュ起動の保証ではありません。測定結果と制限は [`PERFORMANCE.ja.md`](PERFORMANCE.ja.md) を参照してください。

ネイティブ実行ファイルは `target/release/toonify`（Windowsは `toonify.exe`）です。適切なRustターゲットとリンカー／SDKで対象成果物をビルドします。

| プラットフォーム | ターゲット |
| --- | --- |
| Linux x86_64、静的 | `x86_64-unknown-linux-musl` |
| Linux aarch64、静的 | `aarch64-unknown-linux-musl` |
| macOS Intel | `x86_64-apple-darwin` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --locked --target x86_64-unknown-linux-musl
```

クロスコンパイルには互換リンカーも必要です。macOSにはApple SDK、MSVCにはWindowsビルドツールが必要です。公開前に各ネイティブ対象で同じテストを実行してください。このリポジトリはソースと手順を提供するもので、事前ビルド済み成果物の公開や全対象環境の検証完了を主張しません。

## 設計と仕様

- [`SPEC.ja.md`](SPEC.ja.md)：v0.1.0の規範的な動作と、従来の未確定課題に対する判断。
- [`DESIGN.ja.md`](DESIGN.ja.md)：実装した構造、検証、性能上のトレードオフ。
- [`VERIFICATION.ja.md`](VERIFICATION.ja.md)：CIの実行証跡、外部適合性テストの結果、検証の限界。
- 上流レイアウトはTOON 4.4のコミット `07796958fad5af04b9436acbf570a351a890607c` に固定しています。正確な数値に関するプロジェクト規則を優先し、キー付き表形式オブジェクトとデコーダーは含めません。

## ライセンス

パッケージは `MIT OR Apache-2.0` を宣言しています。独立したライセンス全文ファイルはまだリポジトリにないため、リリースパッケージ配布前にライセンス資料を確認してください。
