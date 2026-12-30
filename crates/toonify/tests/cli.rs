use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_toonify"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

fn golden(args: &[&str], input: &str, expected: &str) {
    let out = run(args, input.as_bytes());
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    assert_eq!(out.stdout, expected.as_bytes());
    assert!(out.stderr.is_empty(), "{:?}", out);
}

#[test]
fn readme_example_is_emitted_without_a_final_newline() {
    golden(
        &[],
        r#"{"status":"ok","users":[{"id":101,"name":"Alice","role":"admin"},{"id":102,"name":"Bob","role":"editor"}]}"#,
        "status: ok\nusers[2]{id,name,role}:\n  101,Alice,admin\n  102,Bob,editor",
    );
}

#[test]
fn exact_numbers_use_canonical_decimal_and_scientific_forms() {
    golden(
        &[],
        "[-0.00,1.0,1e0,0.000001,0.0000001,1e21,12345678901234567890,1.234567890123456789e-7,10e999999999999999999999,10e-999999999999999999999]",
        "[10]: 0,1,1,0.000001,1e-7,1e+21,12345678901234567890,1.234567890123456789e-7,1e+1000000000000000000000,1e-999999999999999999998",
    );
}

#[test]
fn empty_values_have_context_specific_forms() {
    golden(&[], "{}", "");
    golden(&[], "[]", "[]");
    golden(
        &[],
        r#"{"a":{},"b":[],"c":[{},[],[1,2]]}"#,
        "a:\nb: []\nc[3]:\n  -\n  - [0]:\n  - [2]: 1,2",
    );
}

#[test]
fn nested_tables_follow_first_object_order_at_every_level() {
    golden(
        &[],
        r#"[{"a":1,"n":{"x":2,"y":null}},{"n":{"y":"","x":3},"a":4}]"#,
        "[2]{a,n{x,y}}:\n  1,2,null\n  4,3,\"\"",
    );
}

#[test]
fn list_item_arrays_cannot_use_keyless_tables_but_keyed_fields_can() {
    golden(
        &[],
        r#"[[{"id":1},{"id":2}]]"#,
        "[1]:\n  - [2]:\n    - id: 1\n    - id: 2",
    );
    golden(
        &[],
        r#"[{"rows":[{"id":1},{"id":2}]}]"#,
        "[1]:\n  - rows[2]{id}:\n      1\n      2",
    );
    golden(
        &[],
        r#"[{"n":{"x":1},"other":2}]"#,
        "[1]{n{x},other}:\n  1,2",
    );
    golden(
        &[],
        r#"[{"n":{"x":1},"other":2},0]"#,
        "[2]:\n  - n:\n      x: 1\n    other: 2\n  - 0",
    );
}

#[test]
fn strings_keys_and_header_names_use_separate_quoting_rules() {
    golden(
        &[],
        r##"{"true":"true","a.b":"x,y","a,b":"05","":"#tag","q\"":"\u0000\b\f\n\r\t\\","emoji":"\ud83d\ude00"}"##,
        "true: \"true\"\na.b: \"x,y\"\n\"a,b\": \"05\"\n\"\": \"#tag\"\n\"q\\\"\": \"\\u0000\\u0008\\u000c\\n\\r\\t\\\\\"\nemoji: 😀",
    );
    golden(
        &[],
        r#"[{"a,b":1,"}":2,"":3}]"#,
        "[1]{\"a,b\",\"}\",\"\"}:\n  1,2,3",
    );
    golden(&[], "\"\u{feff}x\"", "\"\u{feff}x\"");
    golden(
        &[],
        r#"["+1","1E2",".5","1.","a b"," a","-x","[]"]"#,
        "[8]: \"+1\",\"1E2\",.5,1.,a b,\" a\",\"-x\",\"[]\"",
    );
}

#[test]
fn projection_keeps_declared_order_without_inventing_missing_values() {
    golden(
        &["-f", "name,id"],
        r#"[{"id":1,"name":"A","drop":0},{"name":"B","id":2}]"#,
        "[2]{name,id}:\n  A,1\n  B,2",
    );
    golden(
        &["--fields=id"],
        r#"[{"id":1},{"name":"A"}]"#,
        "[2]:\n  - id: 1\n  -",
    );
    golden(
        &["-f", "id"],
        r#"{"keep":[{"id":1,"drop":2}],"mixed":[0,{"id":2,"drop":3,"children":[{"id":4,"drop":5}]}]}"#,
        "keep[1]{id}:\n  1\nmixed[2]:\n  - 0\n  - id: 2\n    drop: 3\n    children[1]{id}:\n      4",
    );
}

#[test]
fn root_selection_handles_escapes_empty_keys_and_numeric_object_keys() {
    golden(
        &["-r", r"a\.b.c\\d.0.01"],
        r#"{"a.b":{"c\\d":[{"01":42}]}}"#,
        "42",
    );
    golden(&["--root", ""], r#"{"":7}"#, "7");
    golden(&["-r", "."], r#"{"":{"":8}}"#, "8");
    golden(
        &["-r", "data", "-f", "id", "-i", "4"],
        r#"{"data":[{"id":1,"drop":2}]}"#,
        "[1]{id}:\n    1",
    );
}

#[test]
fn malformed_input_is_rejected_before_any_output_even_outside_the_root() {
    let invalid: &[&[u8]] = &[
        b"",
        b" ",
        b"{} []",
        b"[1,]",
        b"{\"a\":1,\"\\u0061\":2}",
        b"\"\\ud800\"",
        b"{\"\\udfff\":0}",
        b"\"\xff\"",
        b"01",
        b"+1",
        b"1.",
        b"1e",
        b"[NaN]",
        b"\xef\xbb\xbf{}",
        b"{\"keep\":1,\"drop\":{\"x\":1,\"x\":2}}",
    ];
    for input in invalid {
        let out = run(&["--stats"], input);
        assert_eq!(out.status.code(), Some(2), "{:?} {:?}", input, out);
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("[toonify::stats]"));
    }
    let out = run(&["--root", "keep"], invalid.last().unwrap());
    assert_eq!(out.status.code(), Some(2));
    let nested = format!("{}0{}", "[".repeat(129), "]".repeat(129));
    assert_eq!(run(&[], nested.as_bytes()).status.code(), Some(2));
}

#[test]
fn invalid_cli_arguments_fail_without_reading_input() {
    for args in [
        vec!["--unknown"],
        vec!["-é"],
        vec!["--stats", "--stats"],
        vec!["-i2", "--indent=3"],
        vec!["a", "b"],
        vec!["--fields", "id,id"],
        vec!["-f", ""],
        vec!["-f", "a,"],
        vec!["-r", r"a\q"],
        vec!["-r", "a\\"],
        vec!["-i", "0"],
        vec!["-i", "257"],
        vec!["--indent", "-1"],
        vec!["-r"],
        vec!["--help", "--unknown"],
        vec!["--stats=yes"],
        vec!["-i", "+2"],
    ] {
        let out = run(&args, b"");
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty());
    }
    assert_eq!(
        run(&["/nonexistent/toonify-input.json"], b"0")
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn missing_paths_and_noncanonical_or_huge_array_indices_are_path_errors() {
    for path in [
        "missing",
        "0.x",
        "01",
        "-1",
        "9999999999999999999999999999999999999999",
    ] {
        let out = run(&["-r", path], b"[1]");
        assert_eq!(out.status.code(), Some(3), "{path}: {out:?}");
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn help_and_version_do_not_read_stdin_and_use_stdout() {
    for flag in ["--help", "-h", "--version", "-V"] {
        let out = run(&[flag], b"invalid");
        assert_eq!(out.status.code(), Some(0));
        assert!(!out.stdout.is_empty());
        assert!(out.stderr.is_empty());
    }
    assert_eq!(run(&["--version"], b"").stdout, b"toonify 0.1.0\n");
}

#[test]
fn stats_count_raw_utf8_bytes_and_copy_the_byte_percentage_for_tokens() {
    let out = run(&["--stats"], "\"😀\"".as_bytes());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, "😀".as_bytes());
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.contains("6 B -> 4 B (-33.33%)"), "{err}");
    assert!(err.contains("1 -> 1 (-33.33%)"));
    assert!(err.contains("Elapsed Time:"));
    let empty = run(&["--stats"], b"{}");
    assert!(
        String::from_utf8(empty.stderr)
            .unwrap()
            .contains("2 B -> 0 B (-100.00%)")
    );
}

#[test]
fn named_file_takes_precedence_over_stdin() {
    let path = std::env::temp_dir().join(format!("toonify-{}-file.json", std::process::id()));
    std::fs::write(&path, b"{\"file\":true}").unwrap();
    let out = run(&["--", path.to_str().unwrap()], b"invalid");
    std::fs::remove_file(path).unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, b"file: true");
}

#[cfg(unix)]
#[test]
fn a_closed_output_pipe_returns_exit_code_four() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_toonify"))
        .arg("--stats")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    child.stdin.take().unwrap().write_all(b"[1,2,3]").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(4), "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("[toonify::stats]"));
}

#[test]
fn nonuniform_columns_use_list_form_and_projection_preserves_literal_names() {
    golden(
        &[],
        r#"[{"a":null},{"a":{"x":1}}]"#,
        "[2]:\n  - a: null\n  - a:\n      x: 1",
    );
    golden(&[], r#"[{"a":{}},{"a":{}}]"#, "[2]:\n  - a:\n  - a:");
    golden(
        &[],
        r#"[{"a":[1]},{"a":[2]}]"#,
        "[2]:\n  - a[1]: 1\n  - a[1]: 2",
    );
    golden(
        &["--fields", " id,a.b"],
        r#"[{"id":0," id":1,"a.b":2}]"#,
        "[1]{\" id\",a.b}:\n  1,2",
    );
}

#[test]
fn the_documented_depth_limit_accepts_exactly_128_containers() {
    let input = format!("{}0{}", "[".repeat(128), "]".repeat(128));
    let out = run(&[], input.as_bytes());
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn filenames_can_contain_non_utf8_bytes() {
    use std::os::unix::ffi::OsStringExt;
    let directory = std::env::temp_dir().join(format!("toonify-{}-nonutf8", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join(std::ffi::OsString::from_vec(b"input-\xff.json".to_vec()));
    std::fs::write(&path, b"42").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_toonify"))
        .arg("--")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_dir_all(directory).unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"42");
    assert!(out.stderr.is_empty());
}

#[test]
fn attached_short_values_preserve_embedded_equals_signs() {
    golden(&["-ra=b"], r#"{"a=b":42}"#, "42");
    golden(&["-r=a=b"], r#"{"a=b":42}"#, "42");
    golden(
        &["-fa=b,id"],
        r#"[{"id":1,"a=b":2,"drop":3}]"#,
        "[1]{\"a=b\",id}:\n  2,1",
    );
    golden(&["--root=a=b"], r#"{"a=b":42}"#, "42");
}

#[cfg(unix)]
#[test]
fn non_utf8_option_names_are_usage_errors_even_with_help() {
    use std::os::unix::ffi::OsStringExt;
    let out = Command::new(env!("CARGO_BIN_EXE_toonify"))
        .arg("--help")
        .arg(std::ffi::OsString::from_vec(b"--bad-\xff".to_vec()))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(!out.stderr.is_empty());
}

#[test]
fn wide_rows_in_a_different_member_order_resolve_every_column() {
    let count = 2000;
    let member = |i: usize| format!(r#""k{i}":{i}"#);
    let forward: Vec<_> = (0..count).map(member).collect();
    let backward: Vec<_> = (0..count).rev().map(member).collect();
    let input = format!(
        r#"[{{"n":{{{f}}},"z":0}},{{"z":1,"n":{{{b}}}}}]"#,
        f = forward.join(","),
        b = backward.join(","),
    );
    let names: Vec<_> = (0..count).map(|i| format!("k{i}")).collect();
    let cells: Vec<_> = (0..count).map(|i| i.to_string()).collect();
    let cells = cells.join(",");
    let expected = format!(
        "[2]{{n{{{}}},z}}:\n  {cells},0\n  {cells},1",
        names.join(",")
    );
    golden(&[], &input, &expected);
}
