#![cfg(feature = "use_output")]

use std::fs;
use std::process::Command;

fn write_sample_ts(path: &std::path::Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        path,
        [
            "export function sample(x: number): number {",
            "  const a = x + 1;",
            "  const b = a * 2;",
            "  const c = b - 3;",
            "  const d = c + 4;",
            "  const e = d * 5;",
            "  return e;",
            "}",
            "",
        ]
        .join("\n"),
    )
    .unwrap();
}

fn run_fta_json(project: &std::path::Path, args: &[&str]) -> Vec<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project)
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "args={args:?}, stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut names: Vec<String> = parsed
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["file_name"].as_str().unwrap().replace('\\', "/"))
        .collect();
    names.sort();
    names
}

#[test]
fn cli_list_options_extend_defaults_and_preserve_brace_globs() {
    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("kept.ts"));
    write_sample_ts(&project.path().join("extra.mjs"));
    write_sample_ts(&project.path().join("extra.cjs"));
    write_sample_ts(&project.path().join("types.d.ts"));
    write_sample_ts(&project.path().join("unit.test.ts"));
    write_sample_ts(&project.path().join("unit.spec.ts"));
    write_sample_ts(&project.path().join("other.ignored.ts"));
    write_sample_ts(&project.path().join("dist/built.ts"));
    write_sample_ts(&project.path().join("generated/gen.ts"));
    write_sample_ts(&project.path().join("vendor/lib.ts"));

    let names = run_fta_json(
        project.path(),
        &[
            "--extensions",
            ".mjs",
            "--extensions",
            ".cjs",
            "--exclude-filenames",
            "*.{test,spec}.ts",
            "--exclude-filenames",
            ".ignored.ts",
            "--exclude-directories",
            "generated",
            "--exclude-directories",
            "/vendor",
        ],
    );

    assert_eq!(names, vec!["extra.cjs", "extra.mjs", "kept.ts"]);
}

#[test]
fn cli_list_option_overrides_only_matching_fta_json_list_while_keeping_defaults() {
    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("default.ts"));
    write_sample_ts(&project.path().join("types.d.ts"));
    write_sample_ts(&project.path().join("from_json.mts"));
    write_sample_ts(&project.path().join("from_cli.mjs"));
    write_sample_ts(&project.path().join("story.story.ts"));
    write_sample_ts(&project.path().join("other.ignored.ts"));
    write_sample_ts(&project.path().join("dist/built.ts"));
    write_sample_ts(&project.path().join("json_dir/file.ts"));
    write_sample_ts(&project.path().join("cli_dir/file.ts"));
    fs::write(
        project.path().join("fta.json"),
        r#"{
            "extensions": [".mts"],
            "exclude_filenames": [".story.ts"],
            "exclude_directories": ["json_dir"]
        }"#,
    )
    .unwrap();

    // Without CLI list flags: fta.json extends defaults.
    let baseline = run_fta_json(project.path(), &[]);
    assert_eq!(
        baseline,
        vec![
            "cli_dir/file.ts",
            "default.ts",
            "from_json.mts",
            "other.ignored.ts"
        ]
    );

    // With --extensions .mjs: overrides only extensions additions.
    let ext_overridden = run_fta_json(project.path(), &["--extensions", ".mjs"]);
    assert_eq!(
        ext_overridden,
        vec![
            "cli_dir/file.ts",
            "default.ts",
            "from_cli.mjs",
            "other.ignored.ts"
        ]
    );

    // With --exclude-filenames .ignored.ts: story.story.ts reappears while default
    // .d.ts and untouched fta.json extensions/exclude_directories remain active.
    let fn_overridden = run_fta_json(project.path(), &["--exclude-filenames", ".ignored.ts"]);
    assert_eq!(
        fn_overridden,
        vec![
            "cli_dir/file.ts",
            "default.ts",
            "from_json.mts",
            "story.story.ts"
        ]
    );

    // With --exclude-directories cli_dir: json_dir/file.ts reappears while default
    // dist/ and untouched fta.json extensions/exclude_filenames remain active.
    let dir_overridden = run_fta_json(project.path(), &["--exclude-directories", "cli_dir"]);
    assert_eq!(
        dir_overridden,
        vec![
            "default.ts",
            "from_json.mts",
            "json_dir/file.ts",
            "other.ignored.ts"
        ]
    );
}

#[test]
fn cli_accepts_positional_project_after_repeated_list_flags() {
    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("kept.ts"));
    write_sample_ts(&project.path().join("extra.mjs"));
    write_sample_ts(&project.path().join("skip.test.ts"));
    write_sample_ts(&project.path().join("generated/gen.ts"));

    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .args([
            "--json",
            "--extensions",
            ".mjs",
            "--exclude-filenames",
            "*.test.ts",
            "--exclude-directories",
            "generated",
        ])
        .arg(project.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut names: Vec<String> = parsed
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["file_name"].as_str().unwrap().replace('\\', "/"))
        .collect();
    names.sort();
    assert_eq!(names, vec!["extra.mjs", "kept.ts"]);
}

#[test]
fn cli_list_options_reject_empty_values_invalid_extensions_and_invalid_globs() {
    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("kept.ts"));

    for (bad_args, expected) in [
        (vec!["--extensions", ""], "cannot be empty"),
        (vec!["--extensions", "   "], "cannot be empty"),
        (vec!["--extensions", ".mjs,.cjs"], "comma"),
        (vec!["--extensions", "*.mjs"], "wildcard"),
        (vec!["--extensions", "?.mjs"], "wildcard"),
        (vec!["--extensions", " .mjs"], "whitespace"),
        (vec!["--extensions", ".mjs "], "whitespace"),
        (vec!["--exclude-filenames", ""], "cannot be empty"),
        (vec!["--exclude-filenames", "   "], "cannot be empty"),
        (vec!["--exclude-directories", ""], "cannot be empty"),
        (vec!["--exclude-directories", "   "], "cannot be empty"),
        (
            vec!["--exclude-filenames", "*.{test"],
            "Invalid exclude_filenames pattern",
        ),
        (
            vec!["--exclude-filenames", ".{test"],
            "Invalid exclude_filenames pattern",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_fta"))
            .arg(project.path())
            .args(&bad_args)
            .output()
            .unwrap();
        assert!(
            !output.status.success(),
            "expected failure for {bad_args:?}, stdout={}",
            String::from_utf8_lossy(&output.stdout)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(expected) && !stderr.contains("panicked"),
            "expected '{expected}' for {bad_args:?}, got: {stderr}"
        );
    }
}

#[test]
fn cli_exclude_directories_normalizes_dot_slash_prefix() {
    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("kept.ts"));
    write_sample_ts(&project.path().join("generated/gen.ts"));
    write_sample_ts(&project.path().join("packages/generated/nested.ts"));
    write_sample_ts(&project.path().join("my-generated/keep.ts"));

    let names = run_fta_json(project.path(), &["--exclude-directories", "./generated"]);
    assert_eq!(names, vec!["kept.ts", "my-generated/keep.ts"]);
}

#[test]
fn cli_validates_fta_json_exclude_filenames_and_allows_cli_override() {
    let empty_project = tempfile::tempdir().unwrap();
    fs::write(
        empty_project.path().join("fta.json"),
        r#"{ "exclude_filenames": ["*.{test"] }"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(empty_project.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid exclude_filenames pattern '*.{test'")
            && !stderr.contains("panicked")
            && !stderr.contains("--exclude-filenames"),
        "unexpected stderr: {stderr}"
    );

    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("kept.ts"));
    write_sample_ts(&project.path().join("skip.ok.ts"));
    fs::write(
        project.path().join("fta.json"),
        r#"{ "exclude_filenames": ["*.{test"] }"#,
    )
    .unwrap();

    let names = run_fta_json(project.path(), &["--exclude-filenames", ".ok.ts"]);
    assert_eq!(names, vec!["kept.ts"]);
}

#[test]
fn cli_include_default_extensions_false_excludes_defaults_and_applies_to_cli_flag() {
    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("source.ts"));
    fs::write(
        project.path().join("compiled.js"),
        [
            "export function sample(x) {",
            "  const a = x + 1;",
            "  const b = a * 2;",
            "  const c = b - 3;",
            "  const d = c + 4;",
            "  const e = d * 5;",
            "  return e;",
            "}",
            "",
        ]
        .join("\n"),
    )
    .unwrap();

    // Baseline: omitted include_default_extensions includes default .js and .ts.
    let baseline = run_fta_json(project.path(), &[]);
    assert_eq!(baseline, vec!["compiled.js", "source.ts"]);

    fs::write(
        project.path().join("fta.json"),
        r#"{
            "include_default_extensions": false,
            "extensions": [".ts"]
        }"#,
    )
    .unwrap();

    // fta.json with include_default_extensions: false skips .js and analyzes .ts
    let names = run_fta_json(project.path(), &[]);
    assert_eq!(names, vec!["source.ts"]);

    // CLI --extensions .ts also excludes default .js when include_default_extensions is false
    let cli_names = run_fta_json(project.path(), &["--extensions", ".ts"]);
    assert_eq!(cli_names, vec!["source.ts"]);

    // Empty extensions in fta.json + include_default_extensions: false fails cleanly...
    fs::write(
        project.path().join("fta.json"),
        r#"{ "include_default_extensions": false }"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("No file extensions configured")
            && stderr.contains("include_default_extensions")
            && !stderr.contains("panicked"),
        "unexpected stderr: {stderr}"
    );

    // ...unless --extensions is provided on the CLI.
    let cli_only_names = run_fta_json(project.path(), &["--extensions", ".ts"]);
    assert_eq!(cli_only_names, vec!["source.ts"]);
}

#[test]
fn cli_include_default_extensions_flag_overrides_defaults_without_fta_json() {
    let project = tempfile::tempdir().unwrap();
    write_sample_ts(&project.path().join("source.ts"));
    write_sample_ts(&project.path().join("extra.mts"));
    fs::write(
        project.path().join("compiled.js"),
        [
            "export function sample(x) {",
            "  const a = x + 1;",
            "  const b = a * 2;",
            "  const c = b - 3;",
            "  const d = c + 4;",
            "  const e = d * 5;",
            "  return e;",
            "}",
            "",
        ]
        .join("\n"),
    )
    .unwrap();

    // No fta.json: --include-default-extensions false --extensions .ts skips .js and .mts.
    let names = run_fta_json(
        project.path(),
        &[
            "--include-default-extensions",
            "false",
            "--extensions",
            ".ts",
        ],
    );
    assert_eq!(names, vec!["source.ts"]);

    // No fta.json: --include-default-extensions false without --extensions fails cleanly.
    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--include-default-extensions", "false"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("No file extensions configured")
            && stderr.contains("--include-default-extensions")
            && !stderr.contains("panicked"),
        "unexpected stderr: {stderr}"
    );

    // fta.json with extensions only: CLI --include-default-extensions false skips defaults.
    fs::write(
        project.path().join("fta.json"),
        r#"{ "extensions": [".mts"] }"#,
    )
    .unwrap();
    let json_only_override =
        run_fta_json(project.path(), &["--include-default-extensions", "false"]);
    assert_eq!(json_only_override, vec!["extra.mts"]);

    // fta.json with include_default_extensions: false: CLI --include-default-extensions true re-enables defaults.
    fs::write(
        project.path().join("fta.json"),
        r#"{ "include_default_extensions": false, "extensions": [".mts"] }"#,
    )
    .unwrap();
    let reenabled = run_fta_json(project.path(), &["--include-default-extensions", "true"]);
    assert_eq!(reenabled, vec!["compiled.js", "extra.mts", "source.ts"]);
}
