[English](VERIFICATION.md) | 日本語

# toonify v0.1.0 検証記録

この文書は、`toonify` v0.1.0 の検証方法、実際に確認した結果、未検証の事項を記録します。規範は [`SPEC.ja.md`](SPEC.ja.md) であり、この記録は挙動を変更しません。

実測結果と予定は区別して記載します。CIの成功は、記載した入力についての根拠にすぎず、すべての入力に対する正しさの証明ではありません。以下の件数は、テスト関数の数でもコードカバレッジでもありません。

## 1. 記録済みのCIベースライン

この文書の作成前に、ジョブログをすべて確認した最新のPipelineです。

| 項目 | 値 |
| --- | --- |
| コミット | `a860cce88b15d64f87ab937bc099085cdde4c029` |
| Pipeline | GitLab CI #3132606744 — 成功 |
| 完了日時 | 2026-11-30 13:07:43 UTC（22:07:43 JST） |
| `format-and-lint` | GitLab CI job 18488843142 — 成功 |
| `native-tests` | GitLab CI job 18488843145 — 成功 |
| `external-conformance` | GitLab CI job 18488843148 — 成功 |

これらの実行は、このプロジェクトの旧GitLabリポジトリ（廃止予定）で行いました。リポジトリは現在GitHubにあります。PipelineとジョブのページはURLが利用できなくなる可能性があるため、リンクしていません。IDは参考として残し、結果はこの文書に記録しています。

ジョブログから確認した実行環境：

| 項目 | 値 |
| --- | --- |
| Runner | GitLab.com SaaS Linux amd64（ログ上のCPUは Intel Xeon Platinum 8581C） |
| イメージ | `rust:1.100.0`（`sha256:e84068000361bf3d4a5ba2b7647f62893528b1eb9f847d7a23b493f5ce8ea254`、Debian trixie） |
| Rust | 1.100.0（`0ef1bc386` 2026-11-09）。`rust-toolchain.toml` で固定 |
| Python | 3.13.5（Debianパッケージ `3.13.5-1`）。標準ライブラリのみ使用 |
| Git | 2.47.3 |

この文書を追加するコミットでは、検証スクリプトも変更しています（§6）。文書は自分自身を含むコミットのSHAを記載できません。そのため、そのコミットに対する最終Pipelineは、GitLab CI の Pipeline #3141070873（成功）でした。スクリプトは件数が一致しないと失敗するため、この実行はJSONTestSuite 318ファイル、TOONフィクスチャ134件合格・26件除外（§4）を意味します。この変更は、GitLabのマージリクエスト !1 としてマージしました。

## 2. Rustテスト

job 18488843145 の `cargo test --workspace --locked` では、**25個のテスト関数を実行し、25件合格、0件不合格**でした。

| 対象 | テスト数 |
| --- | ---: |
| `src/lib.rs` の単体テスト（`lib`、`number`、`serialize` モジュール） | 5 |
| `src/main.rs` の単体テスト | 0 |
| `tests/cli.rs` の実行ファイルレベルのテスト | 20 |
| ドキュメントテスト | 0 |

この件数には、最初の静的監査の後に追加したCLI回帰テスト2件、`attached_short_values_preserve_embedded_equals_signs`（T01）と `non_utf8_option_names_are_usage_errors_even_with_help`（T02）を含みます。`format-and-lint` では `cargo fmt --check` と `cargo clippy --all-targets -D warnings` を実行し、指摘はありませんでした。

## 3. Pythonによる独立検証（第3-A段階）

Python標準ライブラリのみを使い、実行ファイルをブラックボックスとして扱います。乱数シードを固定しているため、ケースの一覧は再現できます。

| スクリプト | 検証内容 | 件数 | ベースラインの結果 |
| --- | --- | ---: | --- |
| `scripts/verify.py`（シード 20261115） | 厳密な十進数オラクル（`decimal`、精度500桁） | 数値5,000件 | 合格 |
| | Unicode・制御文字の保存 | 文字列134件 | 合格 |
| | 対話的stdinの拒否とhelpの迂回（疑似端末） | 2回実行 | 合格 |
| | stdoutとstatsの書き込み失敗（`/dev/full`） | 2回実行 | 合格 |
| | ディレクトリ入力による読み取り失敗 | 1回実行 | 合格 |
| `scripts/verify_independent.py`（シード 20261129） | JSON受理オラクル：固定・境界26件、正常JSONの乱数生成300件、1バイトの削除・挿入・置換を各300件 | 入力1,226件（受理449件、拒否777件） | 合格 |
| | SPECから導いたTOONの期待出力 | 8件 | 合格 |
| | 乱数生成した均質な表（インデント1/2/4/8/256、後続行のキー順序を変更）を2回ずつ実行して決定性を確認し、`--root`/`--fields` による射影も比較 | 表200件 × 3 = 比較600回 | 合格 |

JSONオラクルは、Pythonの `json.loads` にSPEC固有の条件を追加したものです。デコード後の重複キーを拒否し（`object_pairs_hook`）、`NaN`・`Infinity` を拒否し（`parse_constant`）、すべての文字列とキーをUTF-8へ再エンコードして不正なサロゲートを拒否し、129段以上のコンテナのネストを拒否します。`parse_int=str` と `parse_float=str` により数値リテラルを文字列のまま保持するため、オラクル側で精度は失われません。拒否する入力では終了コード2、空のstdout、空でない診断メッセージを要求します。受理する入力では終了コード0、空のstderr、UTF-8として妥当なstdoutを要求します。

## 4. 外部適合性テストスイート（第3-B段階）

CIでは、両スイートを完全なコミットハッシュで固定してクローンします。各スクリプトは、チェックアウトの `HEAD` をスクリプト内に固定したハッシュと比較し、CIから渡されたハッシュもそれと一致することを要求します。

| スイート | リポジトリ | 固定リビジョン |
| --- | --- | --- |
| JSONTestSuite | <https://github.com/nst/JSONTestSuite> | `1ef36fa01286573e846ac449e8683f8833c5b26a` |
| TOON仕様 4.4 | <https://github.com/toon-format/spec> | `07796958fad5af04b9436acbf570a351a890607c` |

### 4.1 JSONTestSuite（`test_parsing/*.json`、318ファイル）

| 分類 | 期待する終了コード | ファイル数 | ベースラインの結果 |
| --- | --- | ---: | --- |
| `y_`（上流が受理を要求） | 0 | 93 | 93件合格 |
| `n_`（上流が拒否を要求） | 2 | 188 | 188件合格 |
| `i_`（実装依存） | Pythonオラクル（§3） | 35 | 35件合格 |
| SPECに基づく重複キーの例外 | 2 | 2 | 2件合格 |
| **合計** | | **318** | **318件合格、0件不合格** |

明示的な例外は `y_object_duplicated_key.json`（`{"a":"b","a":"c"}`）と `y_object_duplicated_key_and_value.json`（`{"a":"b","a":"b"}`）の2件です。RFC 8259は重複名を許容しますが、SPEC §1.2では終了コード2と定めています。不合格になったケースを、この一覧へ自動的に追加することはありません。

`i_` の35ファイルに対するオラクルの判定は、いずれもSPECの規則から導かれます。

- 受理10件：極端に大きい・小さい指数や、機械整数の範囲を超える整数（`i_number_*`）。SPECは数値に上限を設けず、十進文字列のまま厳密に処理するためです。
- 符号化・サロゲートを理由とする拒否23件：不正・途中で切れた・冗長なUTF-8、BOMの有無を問わないUTF-16入力、ISO-8859-1のバイト列、Unicodeの範囲外の符号位置、対になっていないサロゲートや順序が逆のサロゲート（`i_string_*`、`i_object_key_lone_2nd_surrogate.json`）。
- 深度を理由とする拒否1件：`i_structure_500_nested_arrays.json` は128段を超えます。
- UTF-8のバイト順マークを理由とする拒否1件：`i_structure_UTF-8_BOM_empty_object.json`。JSONの文法にBOMは含まれず、実装もBOMを読み飛ばしません。ただしSPECはこのケースを明記していません（§7参照）。

### 4.2 TOONエンコーダーのフィクスチャ（`tests/fixtures/encode`、160ケース）

記録済みのベースライン（job 18488843148）は、**128件合格、32件除外、0件不合格**でした。除外32件の内訳は次のとおりです。

- カンマ以外の区切り文字のケース18件（`delimiters.json` に17件、`arrays-tabular.json` に1件）。SPEC §2は文書の区切り文字をカンマに固定しており、CLIには区切り文字を指定するオプションがありません。
- `objects-keyed.json` の全14件（ファイル単位で除外）。SPEC §2はキー付き表形式オブジェクト（上流 §9.5）を有効にしていません。

§6の監査で、ファイル単位の除外は広すぎると判断しました。`objects-keyed.json` のうち6件は、オブジェクトが通常のネスト形式のまま出力されることを確かめるケースです。これらは本SPECの対象範囲内で、現行の実行ファイルはすでに合格します。そこで、修正後の `verify_upstream.py` は名前で指定したケースだけを除外し、固定リビジョンにおいて **134件合格・26件除外** となることを要求します。

| 理由 | 件数 | ケース |
| --- | ---: | --- |
| カンマ以外の区切り文字（`\|` またはタブ）、SPEC §2 | 19 | `delimiters.json` の17件、`arrays-tabular.json` の "uses the active delimiter inside nested field groups"、`objects-keyed.json` の "uses the active delimiter in keyed headers and entry-row cells" |
| キー付き表形式の出力、SPEC §2 | 7 | `objects-keyed.json` の "encodes objects of uniform objects in keyed tabular form"、"encodes an eligible root object with a keyless keyed header"、"collapses uniform nested object columns inside keyed headers"、"orders fields by the first entry value's encounter order"、"quotes entry keys per key encoding"、"quotes entry-row cells containing the active delimiter"、"emits a keyed header on the hyphen line when it is the first field of a list item" |

新たに比較対象としたケースは、"keeps single-entry objects in nested form"、"keeps objects in nested form when entry values have differing key sets"、"keeps objects in nested form when a value is primitive"、"keeps objects in nested form when an entry value contains an array"、"never encodes an anonymous array element in keyed tabular form"、"keeps an object of empty objects out of keyed tabular form" の6件です。スクリプトは除外したケースを理由とともにすべて表示し、件数がひとつでも異なれば失敗します。

フィクスチャの入力はPythonでfloatとしてデコードされます。固定リビジョンについて確認したところ、フィクスチャ中のすべての数値リテラルはfloatを経由しても値が変わらず、入力が改変されることはありません。

### 4.3 集計

| 検証 | ケース数・比較回数 | 根拠 |
| --- | ---: | --- |
| 厳密な十進数オラクル | 5,000 | ベースラインのジョブログ |
| JSON構文・変異オラクル | 1,226 | ベースラインのジョブログ |
| TOONの構造・表形式・決定性 | 608 | ベースラインのジョブログ |
| JSONTestSuite | 318 | ベースラインのジョブログ |
| TOONエンコーダーのフィクスチャ | 128（ベースライン）→ 134（修正後のスクリプト） | ベースラインのログ。最終実行：GitLab CI #3141070873（§1） |
| **合計** | **7,280（ベースライン）→ 7,286（修正後）** | |

この合計は、数値、入力文書、出力比較という種類の異なる件数を足し合わせたものです。テスト関数の数でもコードカバレッジでもありません。

## 5. 再現手順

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

検証スクリプトは `-O` を付けずに実行してください。`verify.py` と `verify_independent.py` は `assert` 文で判定するため、`-O` を付けると実行を拒否するようになりました。

## 6. 検証スクリプトの監査（第3-B-3段階）

| ID | 重大度 | 指摘 | 対応 |
| --- | --- | --- | --- |
| A1 | MAJOR | CIはJSONTestSuiteのチェックアウト自身の `HEAD` を `json-revision.txt` に書き出し、それを期待ハッシュとしてスクリプトに渡していたため、比較が失敗することはありませんでした。チェックアウトにも短縮ハッシュ `1ef36fa` を使っていました。 | 修正済み。完全なハッシュをスクリプト内とCI変数の両方に固定し、どちらもチェックアウトの `HEAD` と一致することを要求します。`json-revision.txt` は実行証跡として維持し、`toon-revision.txt` を追加しました。 |
| A2 | MAJOR | `verify.py` と `verify_independent.py` は `assert` で結果を判定しています。`python -O` や `PYTHONOPTIMIZE` の下では、`verify_independent.py` は何もしないバイナリに対しても成功の集計を出力し、終了コード0を返しました。ログの文面だけでは、検証が実際に動いたかを判別できませんでした。 | 修正済み。assertが無効な場合、両スクリプトは0以外の終了コードで終了します。この拒否を確認するCIの手順を追加しました。 |
| A3 | MAJOR | `verify_upstream.py` は `objects-keyed.json` を丸ごと除外しており、オブジェクトをネスト形式のまま保つ対象範囲内の6件も除外していました。 | 修正済み。名前で指定したキー付き出力の7件だけを除外します。結果は134件合格・26件除外です。 |
| A4 | MINOR | 除外条件の正規表現 `\[\d+:` は、通常の期待出力の文字列にも一致し得ました。固定リビジョンでは除外済みのキー付きケースにしか一致しておらず、結果への影響はありませんでした。 | 削除。除外は明示的に指定し、ケースごとに表示します。 |
| A5 | MINOR | 外部スクリプトはどちらも件数を検査しておらず、チェックアウトの欠落や分類の変化があっても、少ない件数のまま成功し得ました。フィクスチャの未知のオプションも無視していました。 | 修正済み。固定リビジョンにおける分類ごとの件数を厳密に検査し、一覧に記載した例外の存在を確認し、未知のフィクスチャオプションを拒否します。 |
| A6 | FOLLOW-UP | `format-and-lint` の `git diff --check` は、変更のないCIの作業ツリーをインデックスと比較するため、何も検査していません。 | 変更なし。ツリー全体の空白検査は既存文書で失敗する可能性があるため、別の変更で扱います。 |
| A7 | FOLLOW-UP | JSONTestSuiteで受理される入力については、終了コード、空のstderr、UTF-8の出力を検査するだけで、TOONの内容は検査していません。 | 制約として記録。 |

妥当性を確認した項目（VERIFIED）：重複キーの例外2件、`i_` オラクルとSPECの整合性、オラクルと固定ケースにおけるUTF-8・サロゲート・重複キー・深度127/128/129の境界、`parse_int=str`/`parse_float=str`、上流フィクスチャの数値のfloat往復、タイムアウト（`TimeoutExpired` は捕捉または伝播）・異常終了（0以外または負の終了コード）・空のフィクスチャ集合の検出、古い実行ファイルの使用（CIの各ジョブは新しいクローンでビルドし、キャッシュは `target/` ではなく `CARGO_HOME` のみ）、固定シード、3ジョブすべてがブロッキング（`allow_failure: false`）であること、失敗時の診断情報。

コミット前に、同じソースをローカルでビルドし（Rust 1.97.0、Python 3.13）、修正後のスクリプトを固定リビジョンのフィクスチャで実行しました。ベースラインの件数を完全に再現し、TOONフィクスチャは134/26となりました。また、誤ったリビジョン引数、短縮ハッシュ、別コミットのチェックアウト、フィクスチャファイルの削除、`-O`、何もしないバイナリのそれぞれで、意図どおりに失敗しました。このローカル実行は補助的な確認であり、記録として扱う結果はCIでの実行だけです。

## 7. 検証の限界と未検証事項

- **オラクルの独立性。** PythonオラクルはRustのパーサーとは別に書かれていますが、どちらも同じ作成者によるSPECの解釈に基づいています。両者の一致は、共通の誤読がないことを保証しません。
- **カバレッジ誘導型のFuzzingやプロパティベーステストは未実施**です（第3-C段階で予定）。変異検証は固定シードによる1バイト単位のもので、網羅的ではありません。
- **TOONデコーダーによる往復検証はありません。** 出力は期待出力やSPECから導いた期待値と比較しており、デコードして元に戻すことは行っていません。
- **§4.1のBOM拒否**は実装依存の挙動です。今後の変更でSPECに明記すべきです。
- **性能。** 暫定目標であるピークRSS 30MB未満は、ノード数の多い入力では達成できていません。GitLab CIでRust 1.100.0により再測定した値は71.26MBと172.26MBです（[`PERFORMANCE.ja.md`](PERFORMANCE.ja.md) 参照）。コールドスタートの測定は未実施です。
- **移植性。** CIで実行しているのはネイティブのx86_64 Linux（glibc）だけです。過去のクロスビルド（x86_64/aarch64 musl、macOS・Windowsのコンパイル確認）はRust 1.100.0固定より前の実績であり、現在のコミットに対する結果ではありません。macOS・Windows・ARMでの実行テストと、アーキテクチャ間のバイト単位の出力一致は未完了です。
- **配布。** リリースバイナリ、タグ、ライセンス全文ファイルはまだ作成していません。

v0.1.0 の正式リリースは別の工程であり、明示的な承認が必要です。
