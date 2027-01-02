//
// E2E Testing
//

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use std::fs;

fn jqc() -> Command {
    let jq_runs = std::process::Command::new("jq")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    assert!(
        jq_runs,
        "the E2E tests need jq on PATH: https://jqlang.org/download/"
    );
    Command::cargo_bin("jqc").unwrap()
}

fn fixture(name: &str) -> String {
    format!("tests/fixtures/{name}")
}

// ---------------------------------------------------------------------------
// Filter mode
// ---------------------------------------------------------------------------

#[test]
fn filter_number() {
    jqc()
        .args([".port", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("3000\n");
}

#[test]
fn filter_string() {
    jqc()
        .args([".host", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("\"localhost\"\n");
}

#[test]
fn filter_bool() {
    jqc()
        .args([".debug", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("false\n");
}

#[test]
fn filter_array() {
    jqc()
        .args([".plugins", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("[\n  \"core\",\n  \"auth\"\n]\n");
}

#[test]
fn filter_identity_pretty_prints() {
    let out = jqc()
        .args([".", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    // comments are stripped in filter output; verify JSON fields survive
    assert!(stdout.contains("\"host\""), "host field missing: {stdout}");
    assert!(stdout.contains("\"port\""), "port field missing: {stdout}");
    assert!(
        stdout.contains("\"plugins\""),
        "plugins field missing: {stdout}"
    );
}

#[test]
fn filter_stdin_plain_json() {
    jqc()
        .arg(".port")
        .write_stdin(r#"{"port": 8080}"#)
        .assert()
        .success()
        .stdout("8080\n");
}

#[test]
fn filter_stdin_jsonc_with_comments() {
    jqc()
        .arg(".port")
        .write_stdin("{ /* config */ \"port\": 8080 }")
        .assert()
        .success()
        .stdout("8080\n");
}

#[test]
fn filter_raw_output_string() {
    jqc()
        .args(["-r", ".host", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("localhost\n");
}

#[test]
fn filter_raw_output_number() {
    // -r on a non-string value outputs the value as-is (no quotes to strip)
    jqc()
        .args(["-r", ".port", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("3000\n");
}

#[test]
fn filter_compact_output() {
    jqc()
        .args(["-c", ".plugins", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("[\"core\",\"auth\"]\n");
}

#[test]
fn filter_null_input_constructs_object() {
    jqc()
        .args(["-n", "{a: 1, b: 2}"])
        .assert()
        .success()
        .stdout("{\n  \"a\": 1,\n  \"b\": 2\n}\n");
}

#[test]
fn filter_null_input_range() {
    jqc()
        .args(["-n", "[range(5)]"])
        .assert()
        .success()
        .stdout("[\n  0,\n  1,\n  2,\n  3,\n  4\n]\n");
}

#[test]
fn filter_null_input_compact() {
    jqc()
        .args(["-n", "-c", "{a: 1}"])
        .assert()
        .success()
        .stdout("{\"a\":1}\n");
}

#[test]
fn filter_null_input_long_flag() {
    jqc()
        .args(["--null-input", "1 + 1"])
        .assert()
        .success()
        .stdout("2\n");
}

#[test]
fn filter_null_input_reads_files_with_inputs() {
    jqc()
        .args(["-n", "-c", "[inputs | .port]", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout("[3000]\n");
}

#[test]
fn filter_null_input_does_not_read_stdin() {
    // Must not block/hang or attempt to parse whatever is on stdin.
    jqc()
        .args(["-n", "1"])
        .write_stdin("this is not valid JSON at all {{{")
        .assert()
        .success()
        .stdout("1\n");
}

#[test]
fn filter_null_input_raw_output() {
    jqc()
        .args(["-n", "-r", "\"hello\""])
        .assert()
        .success()
        .stdout("hello\n");
}

#[test]
fn filter_null_input_force_color() {
    let out = jqc().args(["-n", "-C", "1"]).output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("\u{1b}["),
        "expected ANSI color codes in output: {stdout:?}"
    );
}

#[test]
fn filter_null_input_monochrome() {
    jqc()
        .args(["-n", "-M", "-C", "1"])
        .assert()
        .success()
        .stdout("1\n");
}

#[test]
fn filter_null_input_multiple_output_values() {
    jqc()
        .args(["-n", "-c", "1,2,3"])
        .assert()
        .success()
        .stdout("1\n2\n3\n");
}

#[test]
fn filter_null_input_empty_output() {
    jqc().args(["-n", "empty"]).assert().success().stdout("");
}

#[test]
fn filter_invalid_syntax_error() {
    jqc()
        .args([".foo[", &fixture("config.jsonc")])
        .assert()
        .code(3)
        .stderr(contains("syntax error"));
}

// ---------------------------------------------------------------------------
// Assign-family operators (=, |=, +=, -=, *=, /=, %=, //=)
// ---------------------------------------------------------------------------

#[test]
fn assign_number_preserves_comments() {
    let out = jqc()
        .args(["--edit", ".port = 8080", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(stdout.contains("8080"), "value not updated: {stdout}");
    assert!(
        stdout.contains("// default port"),
        "inline comment lost: {stdout}"
    );
    assert!(
        stdout.contains("// Server settings"),
        "line comment lost: {stdout}"
    );
}

#[test]
fn assign_string_value() {
    let out = jqc()
        .args(["--edit", ".host = \"production\"", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("\"production\""),
        "value not updated: {stdout}"
    );
}

#[test]
fn assign_nested_path() {
    jqc()
        .args(["--edit", ".server.port = 9090"])
        .write_stdin(r#"{"server": {"port": 3000}}"#)
        .assert()
        .success()
        .stdout(contains("9090"));
}

#[test]
fn assign_update_operator_uses_current_value() {
    // |= : the RHS filter runs against the current value at the path
    jqc()
        .args(["--edit", ".port |= . + 1"])
        .write_stdin(r#"{"port": 3000}"#)
        .assert()
        .success()
        .stdout(contains("3001"));
}

#[test]
fn assign_update_math_operator() {
    jqc()
        .args(["--edit", ".port += 1"])
        .write_stdin(r#"{"port": 3000}"#)
        .assert()
        .success()
        .stdout(contains("3001"));
}

#[test]
fn assign_update_alt_operator_replaces_only_when_falsy() {
    jqc()
        .args(["--edit", ".debug //= true"])
        .write_stdin(r#"{"debug": false}"#)
        .assert()
        .success()
        .stdout(contains("true"));
}

#[test]
fn assign_plus_equals_appends_to_array() {
    // += replaces the old dedicated `push` command for appending to arrays
    let out = jqc()
        .args([
            "--edit",
            ".plugins += [\"logging\"]",
            &fixture("config.jsonc"),
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("\"logging\""),
        "value not appended: {stdout}"
    );
    assert!(stdout.contains("\"core\""), "existing value lost: {stdout}");
    assert!(
        stdout.contains("// Server settings"),
        "comment lost: {stdout}"
    );
}

#[test]
fn assign_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.jsonc");
    fs::copy(fixture("config.jsonc"), &path).unwrap();

    jqc()
        .args([".port = 9090", "--in-place", path.to_str().unwrap()])
        .assert()
        .success();

    let content = fs::read_to_string(&path).unwrap();
    assert!(
        content.contains("9090"),
        "value not updated in-place: {content}"
    );
    assert!(
        content.contains("// default port"),
        "inline comment lost: {content}"
    );
}

#[test]
fn assign_in_place_requires_file() {
    jqc()
        .args([".port = 9090", "--in-place"])
        .write_stdin(r#"{"port": 3000}"#)
        .assert()
        .failure()
        .stderr(contains("--in-place requires a file"));
}

#[test]
fn assign_multi_path_bulk_update() {
    jqc()
        .args(["--edit", ".tags[] += \"!\""])
        .write_stdin(r#"{"tags": ["a", "b"]}"#)
        .assert()
        .success()
        .stdout(contains("\"a!\""))
        .stdout(contains("\"b!\""));
}

#[test]
fn assign_creates_nonexistent_key() {
    jqc()
        .args(["--edit", ".missing = 42", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout(contains("\"missing\": 42"));
}

// ---------------------------------------------------------------------------
// del(...)
// ---------------------------------------------------------------------------

#[test]
fn del_removes_key_and_preserves_other_comments() {
    let out = jqc()
        .args(["--edit", "del(.debug)", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(!stdout.contains("\"debug\""), "key not deleted: {stdout}");
    assert!(
        stdout.contains("// Server settings"),
        "unrelated comment lost: {stdout}"
    );
    assert!(
        stdout.contains("// default port"),
        "unrelated inline comment lost: {stdout}"
    );
}

#[test]
fn del_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.jsonc");
    fs::copy(fixture("config.jsonc"), &path).unwrap();

    jqc()
        .args(["del(.debug)", "--in-place", path.to_str().unwrap()])
        .assert()
        .success();

    let content = fs::read_to_string(&path).unwrap();
    assert!(
        !content.contains("\"debug\""),
        "key not deleted in-place: {content}"
    );
    assert!(
        content.contains("// Server settings"),
        "comment lost: {content}"
    );
}

#[test]
fn del_in_place_requires_file() {
    jqc()
        .args(["del(.debug)", "--in-place"])
        .write_stdin(r#"{"debug": false}"#)
        .assert()
        .failure()
        .stderr(contains("--in-place requires a file"));
}

#[test]
fn del_array_element() {
    jqc()
        .args(["--edit", "del(.tags[0])"])
        .write_stdin(r#"{"tags": ["a", "b"]}"#)
        .assert()
        .success()
        .stdout(contains("\"b\""));
}

#[test]
fn del_nonexistent_key_is_noop() {
    let out = jqc()
        .args(["--edit", "del(.missing)", &fixture("config.jsonc")])
        .output()
        .unwrap();
    assert!(out.status.success());
}

// ---------------------------------------------------------------------------
// Array filter
// ---------------------------------------------------------------------------

#[test]
fn filter_array_index() {
    jqc()
        .arg(".plugins[0]")
        .write_stdin(r#"{"plugins": ["core", "auth"]}"#)
        .assert()
        .success()
        .stdout("\"core\"\n");
}

#[test]
fn filter_array_expansion_multiple_outputs() {
    jqc()
        .arg(".plugins[]")
        .write_stdin(r#"{"plugins": ["core", "auth"]}"#)
        .assert()
        .success()
        .stdout("\"core\"\n\"auth\"\n");
}

// ---------------------------------------------------------------------------
// Real-world fixture: VS Code settings.jsonc
// ---------------------------------------------------------------------------

#[test]
fn vscode_filter_tab_size() {
    // Keys like "editor.tabSize" contain dots; jq quoted-key syntax is required
    jqc()
        .args([r#"."editor.tabSize""#, &fixture("vscode-settings.jsonc")])
        .assert()
        .success()
        .stdout("2\n");
}

#[test]
fn vscode_assign_tab_size_preserves_comments() {
    let out = jqc()
        .args([
            "--edit",
            r#"."editor.tabSize" = 4"#,
            &fixture("vscode-settings.jsonc"),
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("\"editor.tabSize\": 4"),
        "value not updated: {stdout}"
    );
    assert!(stdout.contains("// Editor"), "comment lost: {stdout}");
    assert!(
        stdout.contains("/* Formatter */"),
        "block comment lost: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// Real-world fixture: tsconfig.jsonc
// ---------------------------------------------------------------------------

#[test]
fn tsconfig_filter_nested_target() {
    jqc()
        .args([".compilerOptions.target", &fixture("tsconfig.jsonc")])
        .assert()
        .success()
        .stdout("\"ES2022\"\n");
}

#[test]
fn tsconfig_assign_strict_preserves_inline_comment() {
    let out = jqc()
        .args([
            "--edit",
            ".compilerOptions.strict = false",
            &fixture("tsconfig.jsonc"),
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(stdout.contains("false"), "value not updated: {stdout}");
    assert!(
        stdout.contains("// enable all strict checks"),
        "inline comment lost: {stdout}"
    );
    assert!(
        stdout.contains("/* Paths */"),
        "block comment lost: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// Real-world fixture: deno.jsonc
// ---------------------------------------------------------------------------

#[test]
fn deno_filter_version() {
    jqc()
        .args([".version", &fixture("deno.jsonc")])
        .assert()
        .success()
        .stdout("\"0.1.0\"\n");
}

#[test]
fn deno_assign_plus_equals_lint_tag_preserves_comments() {
    let out = jqc()
        .args([
            "--edit",
            ".lint.rules.tags += [\"strict\"]",
            &fixture("deno.jsonc"),
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("\"strict\""),
        "value not appended: {stdout}"
    );
    assert!(
        stdout.contains("\"recommended\""),
        "existing value lost: {stdout}"
    );
    assert!(stdout.contains("// Task runner"), "comment lost: {stdout}");
    assert!(
        stdout.contains("/* Import map */"),
        "block comment lost: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// Color / monochrome flags
// ---------------------------------------------------------------------------

#[test]
fn filter_force_color_output() {
    // -C forces ANSI codes even when stdout is a pipe (non-TTY)
    let out = jqc()
        .args(["-C", ".", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("\x1b["),
        "ANSI codes missing with -C: {stdout}"
    );
}

#[test]
fn filter_monochrome_suppresses_color() {
    // -M disables color even when -C is also given
    let out = jqc()
        .args(["-C", "-M", ".", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        !stdout.contains("\x1b["),
        "ANSI codes present despite -M: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// Error cases
// ---------------------------------------------------------------------------

#[test]
fn assign_creates_nonexistent_nested_key() {
    jqc()
        .args([
            "--edit",
            ".compilerOptions.newOption = true",
            &fixture("tsconfig.jsonc"),
        ])
        .assert()
        .success()
        .stdout(contains("\"newOption\": true"));
}

#[test]
fn del_nonexistent_key_via_stdin_is_noop() {
    jqc()
        .args(["--edit", "del(.missing)"])
        .write_stdin(r#"{"port": 3000}"#)
        .assert()
        .success();
}

#[test]
fn del_preserves_adjacent_block_comment() {
    // /* Feature flags */ sits above "debug"; deleting "debug" must keep the block comment
    let out = jqc()
        .args(["--edit", "del(.debug)", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("/* Feature flags */"),
        "block comment lost: {stdout}"
    );
}

#[test]
fn error_nonexistent_file() {
    jqc()
        .args([".", "no_such_file.jsonc"])
        .assert()
        .failure()
        .stderr(contains("Failed to read"));
}

#[test]
fn no_filter_defaults_to_identity() {
    // jq-compatible: no filter → implicit "."
    jqc()
        .write_stdin(r#"{"port": 3000}"#)
        .assert()
        .success()
        .stdout(contains("\"port\""));
}

// ---------------------------------------------------------------------------
// fmt
// ---------------------------------------------------------------------------

#[test]
fn fmt_preserves_comments() {
    let out = jqc()
        .args(["fmt", &fixture("config.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("// Server settings"),
        "line comment lost: {stdout}"
    );
    assert!(
        stdout.contains("// default port"),
        "inline comment lost: {stdout}"
    );
    assert!(
        stdout.contains("/* Feature flags */"),
        "block comment lost: {stdout}"
    );
    assert!(stdout.contains("\"port\""), "field lost: {stdout}");
}

#[test]
fn fmt_stdin() {
    jqc()
        .arg("fmt")
        .write_stdin("{ /* hi */ \"port\": 3000 }")
        .assert()
        .success()
        .stdout(contains("/* hi */"));
}

#[test]
fn fmt_preserves_large_number() {
    let input = "{\"amount\": 1e400, /* keep */ \"n\": 1}\n";
    jqc()
        .arg("fmt")
        .write_stdin(input)
        .assert()
        .success()
        .stdout(input);
}

#[test]
fn fmt_accepts_several_values() {
    let input = "{\"a\": 1} // first\n[2] 3\n";
    jqc()
        .arg("fmt")
        .write_stdin(input)
        .assert()
        .success()
        .stdout(input);
}

#[test]
fn fmt_rejects_hex_beyond_u64() {
    jqc()
        .arg("fmt")
        .write_stdin("0x10000000000000000")
        .assert()
        .code(5)
        .stdout("")
        .stderr(contains("out of range"));
}

#[test]
fn fmt_invalid_jsonc_errors() {
    jqc()
        .arg("fmt")
        .write_stdin("{not valid")
        .assert()
        .failure()
        .stderr(contains("Failed to parse JSONC"));
}

#[test]
fn fmt_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.jsonc");
    fs::copy(fixture("config.jsonc"), &path).unwrap();

    jqc()
        .args(["fmt", "--in-place", path.to_str().unwrap()])
        .assert()
        .success();

    let content = fs::read_to_string(&path).unwrap();
    assert!(
        content.contains("// Server settings"),
        "comment lost: {content}"
    );
    assert!(content.contains("\"port\""), "field lost: {content}");
}

#[test]
fn fmt_in_place_requires_file() {
    jqc()
        .args(["fmt", "--in-place"])
        .write_stdin("{ \"port\": 3000 }")
        .assert()
        .failure()
        .stderr(contains("--in-place requires a file"));
}

// ---------------------------------------------------------------------------
// Tricky comment positions (tricky.jsonc)
// ---------------------------------------------------------------------------

#[test]
fn fmt_preserves_file_leading_comment() {
    let out = jqc()
        .args(["fmt", &fixture("tricky.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("// leading line comment"),
        "file-leading line comment lost: {stdout}"
    );
    assert!(
        stdout.contains("/* leading block comment */"),
        "file-leading block comment lost: {stdout}"
    );
}

#[test]
fn fmt_preserves_comment_between_array_elements() {
    let out = jqc()
        .args(["fmt", &fixture("tricky.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("/* comment between elements */"),
        "inter-element block comment lost: {stdout}"
    );
    assert!(
        stdout.contains("// comment before first element"),
        "pre-element line comment lost: {stdout}"
    );
    assert!(
        stdout.contains("// comment on last element"),
        "trailing element line comment lost: {stdout}"
    );
}

#[test]
fn fmt_preserves_inline_block_comment_between_key_and_value() {
    let out = jqc()
        .args(["fmt", &fixture("tricky.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("/* inline block comment */"),
        "inline block comment between key and value lost: {stdout}"
    );
}

#[test]
fn assign_plus_equals_preserves_comment_between_array_elements() {
    let out = jqc()
        .args(["--edit", ".tags += [\"delta\"]", &fixture("tricky.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        stdout.contains("\"delta\""),
        "new element not appended: {stdout}"
    );
    assert!(
        stdout.contains("/* comment between elements */"),
        "inter-element comment lost after append: {stdout}"
    );
    assert!(
        stdout.contains("// comment before first element"),
        "pre-element comment lost after append: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// edge.jsonc — comment-like strings, value types, non-ASCII
// ---------------------------------------------------------------------------

#[test]
fn filter_string_with_url_containing_double_slash() {
    jqc()
        .args([".url", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("\"https://example.com/path\"\n");
}

#[test]
fn filter_string_containing_line_comment_syntax() {
    jqc()
        .args([".line_comment_in_string", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("\"// not a comment\"\n");
}

#[test]
fn filter_string_containing_block_comment_syntax() {
    jqc()
        .args([".block_comment_in_string", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("\"/* not a comment */\"\n");
}

#[test]
fn filter_null_value() {
    jqc()
        .args([".null_value", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("null\n");
}

#[test]
fn filter_negative_number() {
    jqc()
        .args([".negative", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("-42\n");
}

#[test]
fn filter_japanese_string() {
    jqc()
        .args([".japanese", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("\"日本語テキスト\"\n");
}

#[test]
fn filter_japanese_string_raw() {
    jqc()
        .args(["-r", ".japanese", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("日本語テキスト\n");
}

#[test]
fn filter_emoji_string() {
    jqc()
        .args([".emoji", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("\"🎉\"\n");
}

#[test]
fn filter_mixed_non_ascii() {
    jqc()
        .args([".mixed", &fixture("edge.jsonc")])
        .assert()
        .success()
        .stdout("\"Hello 世界 🌍\"\n");
}

#[test]
fn fmt_preserves_non_ascii_in_values_and_comments() {
    // Verifies that non-ASCII characters in both string values and comments
    // (// 日本語のコメント 🗒️, /* 絵文字フィールド */, // 混在テキスト) survive fmt.
    let out = jqc()
        .args(["fmt", &fixture("edge.jsonc")])
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(stdout.contains("日本語テキスト"), "Japanese value missing");
    assert!(stdout.contains("🎉"), "Emoji value missing");
    assert!(stdout.contains("Hello 世界 🌍"), "Mixed value missing");
    assert!(
        stdout.contains("日本語のコメント 🗒️"),
        "Japanese line comment missing"
    );
    assert!(
        stdout.contains("絵文字フィールド"),
        "Japanese block comment missing"
    );
    assert!(
        stdout.contains("混在テキスト"),
        "Japanese inline comment missing"
    );
}

// ---------------------------------------------------------------------------
// jq builtins through jqc
// ---------------------------------------------------------------------------

#[test]
fn filter_pipe_length() {
    jqc()
        .arg(".plugins | length")
        .write_stdin(r#"{"plugins": ["a", "b", "c"]}"#)
        .assert()
        .success()
        .stdout("3\n");
}

#[test]
fn filter_select() {
    jqc()
        .arg(".plugins[] | select(. == \"auth\")")
        .write_stdin(r#"{"plugins": ["core", "auth", "logger"]}"#)
        .assert()
        .success()
        .stdout("\"auth\"\n");
}

// ---------------------------------------------------------------------------
// Filter mode runs jq
// ---------------------------------------------------------------------------

#[test]
fn jq_not_found_is_reported() {
    jqc()
        .env("PATH", "")
        .args([".", &fixture("config.jsonc")])
        .assert()
        .code(2)
        .stderr(contains("jq not found"));
}

#[test]
fn jq_options_are_passed_through() {
    jqc()
        .args(["-n", "--arg", "x", "hi", "$x"])
        .assert()
        .success()
        .stdout("\"hi\"\n");
    jqc()
        .args(["-nr", "\"x\""])
        .assert()
        .success()
        .stdout("x\n");
}

#[test]
fn multiple_values_with_comments_on_stdin() {
    jqc()
        .args(["-c", "."])
        .write_stdin("1 // one\n{\"a\": 2,} /* two */ [3]")
        .assert()
        .success()
        .stdout("1\n{\"a\":2}\n[3]\n");
}

#[test]
fn multiple_files_are_one_stream() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.jsonc");
    let b = dir.path().join("b.jsonc");
    fs::write(&a, "{\"v\": 1} // a").unwrap();
    fs::write(&b, "{\"v\": 2} // b").unwrap();
    jqc()
        .args([
            "-c",
            "[., input] | map(.v)",
            a.to_str().unwrap(),
            b.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout("[1,2]\n");
}

#[test]
fn broken_input_after_good_input_exits_5() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.jsonc");
    let bad = dir.path().join("bad.jsonc");
    fs::write(&good, "{\"v\": 1}").unwrap();
    fs::write(&bad, "{\"v\": }").unwrap();
    jqc()
        .args(["-c", ".v", good.to_str().unwrap(), bad.to_str().unwrap()])
        .assert()
        .code(5)
        .stdout("1\n")
        .stderr(contains("Failed to parse JSONC in"));
}

#[test]
fn jq_exit_status_is_passed_through() {
    jqc().args([".a"]).write_stdin("1").assert().code(5);
}

#[test]
fn slurpfile_reads_jsonc() {
    let dir = tempfile::tempdir().unwrap();
    let v = dir.path().join("v.jsonc");
    fs::write(&v, "{\"a\": 1} // comment").unwrap();
    jqc()
        .args(["-n", "-c", "--slurpfile", "v", v.to_str().unwrap(), "$v"])
        .assert()
        .success()
        .stdout("[{\"a\":1}]\n");
}

#[test]
fn raw_input_is_not_converted() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("lines.txt");
    fs::write(&f, "// not json\n").unwrap();
    jqc()
        .args(["-R", ".", f.to_str().unwrap()])
        .assert()
        .success()
        .stdout("\"// not json\"\n");
}

#[test]
fn help_and_version() {
    jqc()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("jqc's own options"));
    jqc()
        .arg("--version")
        .assert()
        .success()
        .stdout(contains(concat!("jqc ", env!("CARGO_PKG_VERSION"))))
        .stdout(contains("jq-"));
}

#[test]
fn fmt_accepts_color_option_before_subcommand() {
    let out = jqc()
        .args(["-C", "fmt", &fixture("config.jsonc")])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout).unwrap().contains("\x1b["));
}

// ---------------------------------------------------------------------------
// Review fixes: edit-mode arguments, -e exit status, unreadable files
// ---------------------------------------------------------------------------

#[test]
fn edit_accepts_color_option() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.jsonc");
    fs::write(&path, "{\"a\": 1}\n").unwrap();
    let out = jqc()
        .args(["--edit", "-C", ".a = 2", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout).unwrap().contains("\x1b["));
}

#[test]
fn exit_status_option_keeps_broken_input_failure() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.jsonc");
    let bad = dir.path().join("bad.jsonc");
    fs::write(&good, "{\"x\": false}").unwrap();
    fs::write(&bad, "{\"x\": }").unwrap();
    jqc()
        .args(["-e", ".x", good.to_str().unwrap(), bad.to_str().unwrap()])
        .assert()
        .code(5)
        .stderr(contains("Failed to parse JSONC in"));
}

#[test]
fn unreadable_file_does_not_stop_later_files() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.jsonc");
    let missing = dir.path().join("missing.jsonc");
    fs::write(&good, "{\"v\": 1}").unwrap();
    jqc()
        .args(["-c", ".", missing.to_str().unwrap(), good.to_str().unwrap()])
        .assert()
        .code(2)
        .stdout("{\"v\":1}\n")
        .stderr(contains("Failed to read"));
}

// ---------------------------------------------------------------------------
// Review fixes, cycle 2
// ---------------------------------------------------------------------------

#[test]
fn unreadable_file_is_reported_when_jq_stops_early() {
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("big.json");
    let missing = dir.path().join("missing.json");
    let numbers: Vec<String> = (0..200000).map(|n| n.to_string()).collect();
    fs::write(&big, format!("[{}]", numbers.join(","))).unwrap();
    let big = big.to_str().unwrap();
    jqc()
        .args(["-n", "input|length", missing.to_str().unwrap(), big, big])
        .assert()
        .code(2)
        .stderr(contains("Failed to read"));
}

#[test]
fn parse_error_after_unreadable_file_reports_both() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.jsonc");
    let good = dir.path().join("good.jsonc");
    let missing = dir.path().join("missing.jsonc");
    fs::write(&bad, "{\"x\": }").unwrap();
    fs::write(&good, "{\"x\": 1}").unwrap();
    jqc()
        .args([
            "-c",
            ".",
            missing.to_str().unwrap(),
            bad.to_str().unwrap(),
            good.to_str().unwrap(),
        ])
        .assert()
        .code(2)
        .stderr(contains("Failed to read"))
        .stderr(contains("Failed to parse JSONC in"));
}

#[test]
fn unreadable_file_status_wins_over_jq_error_status() {
    let dir = tempfile::tempdir().unwrap();
    let t = dir.path().join("t.jsonc");
    let missing = dir.path().join("missing.jsonc");
    fs::write(&t, "{\"x\":1}").unwrap();
    jqc()
        .args([".x.y", t.to_str().unwrap(), missing.to_str().unwrap()])
        .assert()
        .code(2);
}

#[test]
fn jq_compile_error_hides_input_failures() {
    // jq checks the filter before it opens any input, so it exits 3 and
    // reports nothing about the inputs.
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.jsonc");
    let missing = dir.path().join("missing.jsonc");
    fs::write(&bad, "{\"x\": }").unwrap();
    let out = jqc().args([".[", bad.to_str().unwrap()]).output().unwrap();
    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(!stderr.contains("Failed to parse JSONC"), "{stderr}");
    let out = jqc()
        .args([".[", missing.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(!stderr.contains("Failed to read"), "{stderr}");
}

#[test]
fn dash_reads_stdin() {
    jqc()
        .args(["-c", ".", "-"])
        .write_stdin("{\"a\": 1} // comment")
        .assert()
        .success()
        .stdout("{\"a\":1}\n");
}

#[test]
fn values_before_a_broken_value_are_output() {
    jqc()
        .args(["-c", "."])
        .write_stdin("1 {\"x\": }")
        .assert()
        .code(5)
        .stdout("1\n")
        .stderr(contains("Failed to parse JSONC in <stdin>"));
}

#[test]
fn raw_input_files_keep_their_position_before_args() {
    let dir = tempfile::tempdir().unwrap();
    let lines = dir.path().join("lines");
    fs::write(&lines, "L1\n").unwrap();
    jqc()
        .args([
            "-Rc",
            "[., $ARGS.positional]",
            lines.to_str().unwrap(),
            "--args",
            "x",
        ])
        .assert()
        .success()
        .stdout("[\"L1\",[\"x\"]]\n");
}

#[test]
fn exit_status_option_without_output_keeps_broken_input_failure() {
    // jq -e exits 4 when there is no output; the broken input must still give 5.
    jqc()
        .args(["-e", "."])
        .write_stdin("{\"x\": }")
        .assert()
        .code(5);
}

#[test]
fn edit_accepts_double_dash() {
    jqc()
        .args(["--edit", "--", ".a = 2"])
        .write_stdin("{}")
        .assert()
        .success()
        .stdout(contains("\"a\""));
}

#[test]
fn inputs_see_the_broken_input() {
    // jq fails when `inputs` reaches the broken value, so nothing is output.
    jqc()
        .args(["-c", "[., inputs]"])
        .write_stdin("1 {\"x\": }")
        .assert()
        .code(5)
        .stdout("");
}

#[test]
fn halt_error_status_is_kept_without_exit_status_option() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.jsonc");
    let bad = dir.path().join("bad.jsonc");
    fs::write(&good, "1").unwrap();
    fs::write(&bad, "{\"x\": }").unwrap();
    jqc()
        .args([
            "halt_error(4)",
            good.to_str().unwrap(),
            bad.to_str().unwrap(),
        ])
        .assert()
        .code(4);
}

#[test]
fn jq_stops_at_a_value_jqc_rejects() {
    // jsonc-parser rejects a lone surrogate that jq would accept; jq must
    // still stop there instead of processing it and the values after it.
    jqc()
        .args(["-c", "[., inputs]"])
        .write_stdin("1 \"\\udc00\" 3")
        .assert()
        .code(5)
        .stdout("");
}

#[test]
fn caught_input_error_keeps_jq_status() {
    jqc()
        .args(["-c", "[try inputs catch \"handled\"]"])
        .write_stdin("1 {\"bad\":}")
        .assert()
        .success()
        .stdout("[\"handled\"]\n");
}

#[test]
fn null_input_keeps_values_before_broken_input() {
    jqc()
        .args(["-nc", "input"])
        .write_stdin("// comment\n1 {\"bad\":}")
        .assert()
        .success()
        .stdout("1\n");
}

#[cfg(unix)]
#[test]
fn non_utf8_argument_is_an_error() {
    use std::os::unix::ffi::OsStrExt;
    jqc()
        .arg(std::ffi::OsStr::from_bytes(b"\xff"))
        .assert()
        .code(2)
        .stderr(contains("not valid UTF-8"));
}

#[test]
fn caught_input_error_with_exit_status_is_not_reported() {
    // -e gives 1 for the false output; the input error was caught.
    jqc()
        .args(["-ne", "try input catch false"])
        .write_stdin("{\"bad\":}")
        .assert()
        .code(1)
        .stderr("");
}

// ---------------------------------------------------------------------------
// Edit mode (--edit / --in-place), computed by jq
// ---------------------------------------------------------------------------

#[test]
fn in_place_requires_a_file() {
    jqc()
        .args([".port", "--in-place"])
        .write_stdin(r#"{"port": 3000}"#)
        .assert()
        .code(2)
        .stderr(contains("--in-place requires a file"));
}

#[test]
fn assign_creates_missing_intermediate_object() {
    // jq creates the parent (#45).
    jqc()
        .args(["--edit", ".server.missing = 42", &fixture("config.jsonc")])
        .assert()
        .success()
        .stdout(contains("\"missing\": 42"));
}

#[test]
fn del_multiple_paths() {
    // #49
    let out = jqc()
        .args(["--edit", "del(.debug, .host)", &fixture("config.jsonc")])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(!stdout.contains("\"debug\""), "{stdout}");
    assert!(!stdout.contains("\"host\""), "{stdout}");
}

#[test]
fn short_i_is_a_jq_option_and_leaves_the_file() {
    // jqc's own options are long-only, so `-i` goes to jq, which rejects it.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.jsonc");
    fs::write(&path, "{\"a\": 1}").unwrap();
    jqc()
        .args(["-i", ".a = 9", path.to_str().unwrap()])
        .assert()
        .code(2);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\": 1}");
}

#[test]
fn edit_rejects_options_that_change_input_or_output() {
    // #68: output-format options are errors in edit mode.
    for option in ["-c", "-r", "-n", "-s", "-S", "--tab", "--seq", "-nc"] {
        jqc()
            .args(["--edit", option, ".a = 1"])
            .write_stdin("{\"a\": 0}")
            .assert()
            .code(2)
            .stderr(contains("cannot be used with --edit"));
    }
    jqc()
        .args(["--edit", "--indent", "4", ".a = 1"])
        .write_stdin("{\"a\": 0}")
        .assert()
        .code(2);
}

#[test]
fn edit_passes_jq_arguments() {
    jqc()
        .args(["--edit", "--arg", "x", "hi", ".a = $x"])
        .write_stdin("{\"a\": 0} // keep")
        .assert()
        .success()
        .stdout("{\"a\": \"hi\"} // keep\n");
}

#[test]
fn edit_with_multiple_results_is_an_error() {
    // #66
    jqc()
        .args(["--edit", ".a = (1, 2)"])
        .write_stdin("{\"a\": 0}")
        .assert()
        .code(5)
        .stderr(contains("2 results"));
}

#[test]
fn edit_rejects_multiple_input_values() {
    jqc()
        .args(["--edit", ".a = 1"])
        .write_stdin("{\"a\": 0} {\"a\": 1}")
        .assert()
        .code(5);
}

#[test]
fn edit_takes_one_input_file() {
    jqc()
        .args([
            "--edit",
            ".a = 1",
            &fixture("config.jsonc"),
            &fixture("config.jsonc"),
        ])
        .assert()
        .code(2);
}

#[test]
fn edit_extends_arrays_and_handles_negative_indexes_and_slices() {
    // #46, #47, #48
    jqc()
        .args(["--edit", ".a[3] = 9 | .b[-1] = 0 | .c[1:] = []"])
        .write_stdin("{\"a\": [1], \"b\": [1, 2], \"c\": [1, 2, 3]}")
        .assert()
        .success()
        .stdout(contains("null"))
        .stdout(contains("9"))
        .stdout(contains("\"c\": [1]"));
}

#[test]
fn jq_failure_leaves_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.jsonc");
    fs::write(&path, "{\"a\": 1} // keep").unwrap();
    jqc()
        .args(["--in-place", ".a.b = 1", path.to_str().unwrap()])
        .assert()
        .code(5);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\": 1} // keep");
}

#[test]
fn in_place_edits_each_file() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.jsonc");
    let b = dir.path().join("b.jsonc");
    fs::write(&a, "{\"v\": 1} // a").unwrap();
    fs::write(&b, "{\"v\": 2} // b").unwrap();
    jqc()
        .args([
            "--in-place",
            ".v += 10",
            a.to_str().unwrap(),
            b.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&a).unwrap(), "{\"v\": 11} // a");
    assert_eq!(fs::read_to_string(&b).unwrap(), "{\"v\": 12} // b");
}

#[cfg(unix)]
#[test]
fn in_place_writes_through_a_symlink() {
    for (args, expected) in [
        (&["--in-place", ".v = 2"][..], "{\"v\": 2} // keep"),
        // fmt writes the same content back, without the BOM.
        (&["fmt", "--in-place"], "{\"v\": 1} // keep"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("real")).unwrap();
        let target = dir.path().join("real/x.jsonc");
        fs::write(&target, "\u{feff}{\"v\": 1} // keep").unwrap();
        // A chain of relative links, into another directory.
        let inner = dir.path().join("inner.jsonc");
        let link = dir.path().join("link.jsonc");
        std::os::unix::fs::symlink("real/x.jsonc", &inner).unwrap();
        std::os::unix::fs::symlink("inner.jsonc", &link).unwrap();
        jqc().args(args).arg(&link).assert().success();
        assert_eq!(
            fs::read_link(&link).unwrap(),
            std::path::Path::new("inner.jsonc")
        );
        assert_eq!(
            fs::read_link(&inner).unwrap(),
            std::path::Path::new("real/x.jsonc")
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), expected, "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn in_place_keeps_the_permissions() {
    use std::os::unix::fs::PermissionsExt;
    for args in [&["--in-place", ".v = 2"][..], &["fmt", "--in-place"]] {
        // 666 is wider than the usual umask lets a new file be.
        for mode in [0o644, 0o666, 0o755, 0o444] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("x.jsonc");
            fs::write(&path, "{\"v\": 1}").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            jqc().args(args).arg(&path).assert().success();
            let after = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
            assert_eq!(after, mode, "{args:?}: {after:o}, expected {mode:o}");
        }
    }
}

#[cfg(unix)]
#[test]
fn in_place_keeps_the_group() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
    let output = std::process::Command::new("id").arg("-G").output().unwrap();
    let groups = String::from_utf8(output.stdout).unwrap();
    for gid in groups.split_whitespace().map(|g| g.parse::<u32>().unwrap()) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.jsonc");
        fs::write(&path, "{\"v\": 1}").unwrap();
        if chown(&path, None, Some(gid)).is_err() {
            continue;
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        jqc()
            .args(["--in-place", ".v = 2"])
            .arg(&path)
            .assert()
            .success();
        let after = fs::metadata(&path).unwrap();
        assert_eq!(after.gid(), gid);
        assert_eq!(after.permissions().mode() & 0o7777, 0o640);
    }
}

/// Run `.v = 2` on `file` in place, and `change` after jqc read its input.
/// Returns jqc's exit status.
#[cfg(unix)]
fn in_place_during(
    dir: &std::path::Path,
    file: &std::path::Path,
    change: impl FnOnce(),
) -> Option<i32> {
    let gate = dir.join("gate");
    let made = std::process::Command::new("mkfifo").arg(&gate).status();
    assert!(made.unwrap().success());
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_jqc"))
        .args(["--in-place", "--rawfile", "gate"])
        .arg(&gate)
        .arg(".v = 2")
        .arg(file)
        .spawn()
        .unwrap();
    // Opening the FIFO waits until jq reads it: jqc has read its input.
    let writer = fs::OpenOptions::new().write(true).open(&gate).unwrap();
    change();
    drop(writer);
    child.wait().unwrap().code()
}

#[cfg(unix)]
#[test]
fn in_place_writes_the_file_it_read() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let [read, other, link] = ["x.jsonc", "other.jsonc", "l.jsonc"].map(|f| dir.path().join(f));
    fs::write(&read, "{\"v\": 1}").unwrap();
    fs::write(&other, "{\"v\": 999}").unwrap();
    symlink(&read, &link).unwrap();
    let status = in_place_during(dir.path(), &link, || {
        fs::remove_file(&link).unwrap();
        symlink(&other, &link).unwrap();
    });
    assert_eq!(status, Some(0));
    assert_eq!(fs::read_to_string(&read).unwrap(), "{\"v\": 2}");
    assert_eq!(fs::read_to_string(&other).unwrap(), "{\"v\": 999}");
}

#[cfg(unix)]
#[test]
fn in_place_keeps_the_permissions_of_the_file_it_read() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let [path, other] = ["x.jsonc", "other.jsonc"].map(|f| dir.path().join(f));
    for (file, mode) in [(&path, 0o600), (&other, 0o666)] {
        fs::write(file, "{\"v\": 1}").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
    }
    in_place_during(dir.path(), &path, || fs::rename(&other, &path).unwrap());
    let after = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(after, 0o600, "{after:o}");
}

#[cfg(unix)]
#[test]
fn in_place_narrows_the_permissions_if_the_group_is_lost() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
    // Needs a file whose group this user isn't in: on macOS a new file gets
    // its directory's group, and /tmp belongs to wheel.
    let dir = tempfile::tempdir().unwrap();
    let output = std::process::Command::new("id").arg("-g").output().unwrap();
    let own = String::from_utf8(output.stdout).unwrap();
    chown(dir.path(), None, Some(own.trim().parse().unwrap())).unwrap();
    let probe = dir.path().join("probe");
    fs::write(&probe, "").unwrap();
    for (mode, expected) in [(0o640, 0o600), (0o604, 0o600), (0o664, 0o644)] {
        let path = dir.path().join("x.jsonc");
        let made = [std::env::temp_dir(), "/tmp".into()].iter().any(|place| {
            let Ok(elsewhere) = tempfile::tempdir_in(place) else {
                return false;
            };
            let file = elsewhere.path().join("x.jsonc");
            fs::write(&file, "{\"v\": 1}").unwrap();
            let gid = fs::metadata(&file).unwrap().gid();
            chown(&probe, None, Some(gid)).is_err() && fs::rename(&file, &path).is_ok()
        });
        if !made {
            eprintln!("skipped: can't make a file with a foreign group here");
            return;
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        jqc()
            .args(["--in-place", ".v = 2"])
            .arg(&path)
            .assert()
            .success();
        let after = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(after, expected, "{mode:o} became {after:o}");
    }
}

#[test]
fn edit_mode_without_edit_option_is_filter_mode() {
    // Without --edit, an assignment is an ordinary jq filter: comments are gone.
    jqc()
        .args(["-c", ".a = 1"])
        .write_stdin("{\"a\": 0} // gone")
        .assert()
        .success()
        .stdout("{\"a\":1}\n");
}

#[test]
fn edit_keeps_untouched_number_spelling() {
    jqc()
        .args(["--edit", ".z = 1"])
        .write_stdin("{\"a\": 1e2, \"b\": 12e-1} // keep")
        .assert()
        .success()
        .stdout(contains("\"a\": 1e2"))
        .stdout(contains("\"b\": 12e-1"))
        .stdout(contains("// keep"));
}

#[test]
fn edit_keeps_double_dash_as_an_option_value() {
    jqc()
        .args(["--edit", "--arg", "x", "--", ".a = $x"])
        .write_stdin("{\"a\": 0}")
        .assert()
        .success()
        .stdout("{\"a\": \"--\"}\n");
}

#[test]
fn edit_accepts_library_path_with_attached_directory() {
    jqc()
        .args(["--edit", "-L/tmp/rsjca", ".a = 1"])
        .write_stdin("{\"a\":0}")
        .assert()
        .success();
}

#[test]
fn edit_dash_reads_stdin() {
    jqc()
        .args(["--edit", ".v = 5", "-"])
        .write_stdin("{\"v\": 1} // c")
        .assert()
        .success()
        .stdout(contains("\"v\": 5"))
        .stdout(contains("// c"));
}

#[test]
fn in_place_dash_is_an_error() {
    jqc()
        .args(["--in-place", ".v = 1", "-"])
        .write_stdin("{\"v\": 0}")
        .assert()
        .code(2)
        .stderr(contains("--in-place requires a file"));
}

#[test]
fn edit_rejects_options_that_print_other_things() {
    for option in [
        "-V",
        "-h",
        "--debug-trace",
        "--debug-trace=all",
        "--debug-dump-disasm",
        "--build-configuration",
        "--run-tests",
    ] {
        jqc()
            .args(["--edit", option, ".a=1"])
            .write_stdin("{\"a\": 0}")
            .assert()
            .code(2)
            .stderr(contains("cannot be used with --edit"));
    }
}

#[test]
fn edit_with_a_trailing_option_missing_its_value_fails() {
    jqc()
        .args(["--edit", ".a = $x", "--arg", "x"])
        .write_stdin("{\"a\": 0}")
        .assert()
        .code(2)
        .stdout("");
}

#[cfg(unix)]
#[test]
fn closed_stdout_ends_quietly() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command as StdCommand, Stdio};

    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("big.jsonc");
    let body: Vec<String> = (0..200_000)
        .map(|i| format!("  \"k{i}\": {i}, // c"))
        .collect();
    fs::write(&big, format!("{{\n{}\n}}", body.join("\n"))).unwrap();
    for args in [vec!["fmt"], vec!["--edit", ".k0 = 1"]] {
        let mut child = StdCommand::new(env!("CARGO_BIN_EXE_jqc"))
            .args(&args)
            .arg(&big)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        // The reader is dropped here, closing the pipe.
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
        assert_eq!(out.status.code(), Some(141), "{args:?}: {stderr}");
    }
}

#[cfg(unix)]
#[test]
fn closed_stdout_ends_help_and_version_quietly() {
    use std::process::{Command as StdCommand, Stdio};

    for arg in ["--help", "--version"] {
        let (reader, writer) = std::io::pipe().unwrap();
        // Closed before jqc starts, so its first write fails.
        drop(reader);
        let out = StdCommand::new(env!("CARGO_BIN_EXE_jqc"))
            .arg(arg)
            .stdout(writer)
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!stderr.contains("panicked"), "{arg}: {stderr}");
        assert_eq!(out.status.code(), Some(141), "{arg}: {stderr}");
    }
}

#[test]
fn seq_reads_jsonc_records() {
    jqc()
        .args(["--seq", "-c", "."])
        .write_stdin("\x1e{\n  // c\n  \"a\": 1,\n}\n\x1e2 3\n")
        .assert()
        .success()
        .stdout("\x1e{\"a\":1}\n\x1e2\n\x1e3\n");
}

#[test]
fn seq_skips_what_jq_skips() {
    // jq skips text before the first RS and a record it can't read, and goes on.
    jqc()
        .args(["--seq", "-c", "."])
        .write_stdin("0\n\x1e{\"a\":}\n\x1e3\n")
        .assert()
        .success()
        .stdout("\x1e3\n")
        .stderr(contains("ignoring parse error"))
        .stderr(contains("Error:").not());
}

#[test]
fn seq_value_followed_by_a_comment_at_eof_is_complete() {
    jqc()
        .args(["--seq", "-c", "."])
        .write_stdin("\x1e1 // c")
        .assert()
        .success()
        .stdout("\x1e1\n");
}

#[test]
fn seq_value_followed_by_a_comment_and_nbsp_at_eof_is_complete() {
    jqc()
        .args(["--seq", "-c", "."])
        .write_stdin("\x1e1 /* c */\u{a0}")
        .assert()
        .success()
        .stdout("\x1e1\n");
}

#[test]
fn edit_overwrites_nan_with_null() {
    jqc()
        .args(["--edit", ".a = null"])
        .write_stdin("{\"a\":NaN}")
        .assert()
        .success()
        .stdout("{\"a\":null}\n");
}

#[test]
fn edit_turns_other_nan_into_null_like_jq() {
    jqc()
        .args(["--edit", ".b = 1"])
        .write_stdin("{\"a\": NaN, \"b\": 0}")
        .assert()
        .success()
        .stdout("{\"a\": null, \"b\": 1}\n");
}

#[test]
fn seq_value_glued_to_a_broken_one_is_skipped() {
    // jq reads `1,` as one broken text, not `1` and then an error.
    jqc()
        .args(["--seq", "-c", "."])
        .write_stdin("\x1e1,\n\x1e2\n\x1e3/*c*/{\"x\":}\n\x1e4\x0c,\n")
        .assert()
        .success()
        .stdout("\x1e2\n\x1e3\n");
}

#[test]
fn seq_keeps_values_before_a_broken_one() {
    jqc()
        .args(["--seq", "-c", "."])
        .write_stdin("\x1e{\"a\":1/*c*/} {\"bad\":}\x1e2\n")
        .assert()
        .success()
        .stdout("\x1e{\"a\":1}\n\x1e2\n");
}

/// jqc with jq's default colors: a developer's own JQ_COLORS or NO_COLOR
/// must not change the colored output the tests expect.
fn jqc_default_colors() -> Command {
    let mut cmd = jqc();
    cmd.env_remove("JQ_COLORS").env_remove("NO_COLOR");
    cmd
}

/// `jq -C -c .` (jq 1.8.2, JQ_COLORS unset) on `COLOR_INPUT`.
const COLOR_INPUT: &str = r#"{"a":[1,null,"s",true,false],"b":{},"c":[],"d":{"e":0}}"#;
const COLOR_JQ: &str = "\x1b[1;39m{\x1b[0m\x1b[1;34m\"a\"\x1b[0m\x1b[1;39m:\x1b[0m\x1b[1;39m[\x1b[0m\x1b[0;39m1\x1b[0m\x1b[1;39m,\x1b[0m\x1b[0;90mnull\x1b[0m\x1b[1;39m,\x1b[0m\x1b[0;32m\"s\"\x1b[0m\x1b[1;39m,\x1b[0m\x1b[0;39mtrue\x1b[0m\x1b[1;39m,\x1b[0m\x1b[0;39mfalse\x1b[0m\x1b[1;39m]\x1b[0m\x1b[1;39m,\x1b[0m\x1b[1;34m\"b\"\x1b[0m\x1b[1;39m:\x1b[0m\x1b[1;39m{}\x1b[0m\x1b[1;39m,\x1b[0m\x1b[1;34m\"c\"\x1b[0m\x1b[1;39m:\x1b[0m\x1b[1;39m[]\x1b[0m\x1b[1;39m,\x1b[0m\x1b[1;34m\"d\"\x1b[0m\x1b[1;39m:\x1b[0m\x1b[1;39m{\x1b[0m\x1b[1;34m\"e\"\x1b[0m\x1b[1;39m:\x1b[0m\x1b[0;39m0\x1b[0m\x1b[1;39m}\x1b[0m\x1b[1;39m}\x1b[0m";

#[test]
fn fmt_colors_like_jq() {
    // jqc adds one newline after the text, as jq does after its output.
    jqc_default_colors()
        .args(["-C", "fmt"])
        .write_stdin(COLOR_INPUT)
        .assert()
        .success()
        .stdout(format!("{COLOR_JQ}\n"));
}

#[test]
fn edit_colors_like_jq() {
    jqc_default_colors()
        .args(["--edit", "-C", "."])
        .write_stdin(COLOR_INPUT)
        .assert()
        .success()
        .stdout(format!("{COLOR_JQ}\n"));
}

#[test]
fn fmt_uses_jq_colors() {
    // `JQ_COLORS=':::::4;36:7;37:1;31' jq -C -c .` (jq 1.8.2) on the same input.
    let expected = "\x1b[7;37m{\x1b[0m\x1b[1;31m\"a\"\x1b[0m\x1b[7;37m:\x1b[0m\x1b[4;36m[\x1b[0m\x1b[m1\x1b[0m\x1b[4;36m,\x1b[0m\x1b[7;37m{}\x1b[0m\x1b[4;36m]\x1b[0m\x1b[7;37m}\x1b[0m";
    jqc_default_colors()
        .env("JQ_COLORS", ":::::4;36:7;37:1;31")
        .args(["-C", "fmt"])
        .write_stdin(r#"{"a":[1,{}]}"#)
        .assert()
        .success()
        .stdout(format!("{expected}\n"));
}

#[test]
fn jq_colors_ninth_field_colors_comments() {
    jqc_default_colors()
        .env("JQ_COLORS", "0;90:0;39:0;39:0;39:0;32:1;39:1;39:1;34:3;36")
        .args(["-C", "fmt"])
        .write_stdin("[1] // c")
        .assert()
        .success()
        .stdout(contains("\x1b[3;36m// c\x1b[0m"));
}

#[test]
fn fmt_warns_about_bad_jq_colors_once() {
    for color in ["-C", "-M"] {
        jqc_default_colors()
            .env("JQ_COLORS", "red")
            .args([color, "fmt"])
            .write_stdin(r#"{"a":1}"#)
            .assert()
            .success()
            .stderr("Failed to set $JQ_COLORS\n");
    }
}

#[test]
fn edit_warns_about_bad_jq_colors_once() {
    // jq warns, in the run of the user's filter only.
    jqc_default_colors()
        .env("JQ_COLORS", "red")
        .args(["--edit", ".a = 2"])
        .write_stdin(r#"{"a":1}"#)
        .assert()
        .success()
        .stdout("{\"a\":2}\n")
        .stderr("Failed to set $JQ_COLORS\n");
}

#[test]
fn edit_filter_sees_jq_colors() {
    jqc_default_colors()
        .env("JQ_COLORS", "0;31")
        .args(["--edit", ".a = $ENV.JQ_COLORS"])
        .write_stdin(r#"{"a":1}"#)
        .assert()
        .success()
        .stdout("{\"a\":\"0;31\"}\n");
}

#[cfg(unix)]
#[test]
fn jq_colors_non_utf8_bytes_like_jq() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    // jq ignores what follows its 8th field, bytes included.
    jqc_default_colors()
        .env("JQ_COLORS", OsStr::from_bytes(b"1:1:1:1:1:1:1:1\xff"))
        .args(["-C", "fmt"])
        .write_stdin("{}")
        .assert()
        .success()
        .stdout("\x1b[1m{}\x1b[0m\n")
        .stderr("");
    // In an earlier field it is invalid, as in jq.
    jqc_default_colors()
        .env("JQ_COLORS", OsStr::from_bytes(b"1\xff"))
        .args(["-M", "fmt"])
        .write_stdin("{}")
        .assert()
        .success()
        .stderr("Failed to set $JQ_COLORS\n");
}

#[test]
fn fmt_dash_reads_stdin() {
    for args in [&["fmt", "-"][..], &["fmt", "--", "-"][..]] {
        jqc()
            .args(args)
            .write_stdin("{\"a\": 1} // c")
            .assert()
            .success()
            .stdout("{\"a\": 1} // c\n");
    }
}

#[test]
fn fmt_in_place_dash_is_an_error() {
    jqc()
        .args(["fmt", "--in-place", "-"])
        .write_stdin("{}")
        .assert()
        .code(2)
        .stderr(contains("--in-place requires a file argument"));
}

#[test]
fn fmt_reads_a_file_named_dash_as_dot_slash_dash() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("-"), "[1] // c").unwrap();
    jqc()
        .current_dir(dir.path())
        .args(["fmt", "./-"])
        .write_stdin("")
        .assert()
        .success()
        .stdout("[1] // c\n");
}

#[test]
fn fmt_and_edit_keep_a_final_newline_single() {
    // The file's own final newline ends the output; no blank line follows.
    jqc()
        .args(["fmt"])
        .write_stdin("{\"a\": 1} // c\n")
        .assert()
        .success()
        .stdout("{\"a\": 1} // c\n");
    jqc()
        .args(["--edit", ".a = 2"])
        .write_stdin("{\"a\": 1} // c\n")
        .assert()
        .success()
        .stdout("{\"a\": 2} // c\n");
    jqc_default_colors()
        .args(["-C", "fmt"])
        .write_stdin("[]\n")
        .assert()
        .success()
        .stdout("\x1b[1;39m[]\x1b[0m\n");
}

// ---------------------------------------------------------------------------
// Byte order mark (BOM)
// ---------------------------------------------------------------------------

/// Creates `files` in a temporary directory and runs jqc there.
fn jqc_with_files(files: &[(&str, &[u8])], args: &[&str]) -> assert_cmd::assert::Assert {
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    jqc().current_dir(dir.path()).args(args).assert()
}

#[test]
fn filter_skips_a_bom_at_the_start_of_the_input() {
    jqc()
        .args(["-c", "."])
        .write_stdin("\u{feff}{\"a\": 1} // c")
        .assert()
        .success()
        .stdout("{\"a\":1}\n");
    jqc()
        .args(["-c", "."])
        .write_stdin("\u{feff}")
        .assert()
        .success()
        .stdout("");
}

#[test]
fn filter_skips_only_a_bom_that_starts_the_stream() {
    let files: &[(&str, &[u8])] = &[
        ("bom", b"\xef\xbb\xbf1"),
        ("two", b"\xef\xbb\xbf\xef\xbb\xbf1"),
        ("plain", b"2\n"),
        ("empty", b""),
        ("space", b" \n"),
        ("only", b"\xef\xbb\xbf"),
    ];
    for (inputs, stdout, status) in [
        (&["bom", "plain"][..], "1\n2\n", 0),
        (&["empty", "bom"], "1\n", 0),
        (&["missing", "bom"], "1\n", 2),
        (&["bom", "bom"], "1\n", 5),
        (&["plain", "bom"], "2\n", 5),
        (&["space", "bom"], "", 5),
        (&["only", "bom"], "", 5),
        (&["two"], "", 5),
    ] {
        let args = [&["."], inputs].concat();
        jqc_with_files(files, &args).code(status).stdout(stdout);
    }
}

#[test]
fn a_cut_off_bom_is_invalid_utf8() {
    let files: &[(&str, &[u8])] = &[("cut", b"\xef\xbb"), ("bom", b"\xef\xbb\xbf1")];
    jqc_with_files(files, &[".", "cut"])
        .code(2)
        .stderr(contains("valid UTF-8"));
    // Like any unreadable file, it doesn't stop the next one.
    jqc_with_files(files, &[".", "cut", "bom"])
        .code(2)
        .stdout("1\n");
}

#[test]
fn seq_leaves_the_bom_to_jq() {
    jqc()
        .args(["--seq", "."])
        .write_stdin("\u{feff}\u{1e}1 // c\n")
        .assert()
        .success()
        .stdout("\u{1e}1\n");
}

#[test]
fn slurpfile_skips_a_leading_bom() {
    let files: &[(&str, &[u8])] = &[
        ("bom", b"\xef\xbb\xbf[1] // c"),
        ("two", b"\xef\xbb\xbf\xef\xbb\xbf1"),
    ];
    let run = |file| jqc_with_files(files, &["-nc", "--slurpfile", "x", file, "$x"]);
    run("bom").success().stdout("[[1]]\n");
    run("two").code(2).stdout("");
}

#[test]
fn raw_input_and_rawfile_keep_the_bom() {
    let files: &[(&str, &[u8])] = &[("bom", b"\xef\xbb\xbf1")];
    jqc_with_files(files, &["-R", ".", "bom"])
        .success()
        .stdout("\"\u{feff}1\"\n");
    jqc_with_files(files, &["-n", "--rawfile", "x", "bom", "$x"])
        .success()
        .stdout("\"\u{feff}1\"\n");
}

#[test]
fn fmt_and_edit_drop_a_leading_bom() {
    let text = "\u{feff}{\n  // c\n  \"a\": 1\n}\n";
    jqc()
        .arg("fmt")
        .write_stdin(text)
        .assert()
        .success()
        .stdout("{\n  // c\n  \"a\": 1\n}\n");
    jqc()
        .args(["--edit", ".a = 2"])
        .write_stdin(text)
        .assert()
        .success()
        .stdout("{\n  // c\n  \"a\": 2\n}\n");
}

#[test]
fn in_place_writes_no_bom() {
    let dir = tempfile::tempdir().unwrap();
    let paths = [dir.path().join("a.jsonc"), dir.path().join("b.jsonc")];
    for args in [&["fmt", "--in-place"][..], &["--in-place", "."]] {
        // `fmt` takes one file; `--in-place` skips the BOM of each file.
        let paths = if args[0] == "fmt" {
            &paths[..1]
        } else {
            &paths
        };
        for path in paths {
            fs::write(path, "\u{feff}{\"a\": 1} // c\n").unwrap();
        }
        jqc().args(args).args(paths).assert().success();
        for path in paths {
            assert_eq!(fs::read_to_string(path).unwrap(), "{\"a\": 1} // c\n");
        }
    }
}

#[test]
fn a_bom_does_not_shift_error_positions() {
    for args in [&["."][..], &["--edit", "."], &["fmt"]] {
        for input in ["{\"a\": 1,, }", "\n{\"a\": 1,, }"] {
            let error = |text: String| {
                let out = jqc().args(args).write_stdin(text).assert().code(5);
                String::from_utf8(out.get_output().stderr.clone()).unwrap()
            };
            let plain = error(input.to_string());
            assert!(plain.contains(" on line "), "{plain}");
            assert_eq!(error(format!("\u{feff}{input}")), plain);
        }
    }
}
