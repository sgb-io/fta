#![cfg(feature = "use_output")]

use std::fs;
use std::process::Command;

fn setup_warning_project() -> tempfile::TempDir {
    let project = tempfile::tempdir().unwrap();

    // Valid JSX inside a .ts file (3 lines): triggers language fallback warning,
    // discarded when --exclude-under >= 3.
    fs::write(
        project.path().join("short_jsx.ts"),
        "export const shortEl = (\n  <div>hi</div>\n);\n",
    )
    .unwrap();

    // Valid JSX inside a .ts file (10 lines, low complexity): triggers language
    // fallback warning and survives --exclude-under 6. Must score below the cap used in
    // the score cap tests, since the first breach found depends on directory order.
    fs::write(
        project.path().join("long_jsx.ts"),
        "export function renderLong() {\n  const a = 1;\n  const b = 2;\n  const c = 3;\n  const d = 4;\n  const e = 5;\n  const f = 6;\n  const g = 7;\n  return <div>{a + b + c + d + e + f + g}</div>;\n}\n",
    )
    .unwrap();

    // Plain TS with higher complexity so it ranks ahead of long_jsx.ts.
    fs::write(
        project.path().join("complex.ts"),
        [
            "export function score(x: number, y: number, z: number): number {",
            "  let acc = 0;",
            "  if (x > 0 && y > 0) { acc += x * y; }",
            "  else if (x < 0 || z > 10) { acc -= z; }",
            "  for (let i = 0; i < x; i++) {",
            "    if (i % 2 === 0) { acc += i; } else { acc -= i; }",
            "  }",
            "  switch (y) {",
            "    case 1: acc += 11; break;",
            "    case 2: acc += 22; break;",
            "    case 3: acc += 33; break;",
            "    default: acc += z > 0 ? z : -z;",
            "  }",
            "  while (acc > 100) { acc = Math.floor(acc / 2); }",
            "  return acc;",
            "}",
            "",
        ]
        .join("\n"),
    )
    .unwrap();

    // Fails both non-JSX and JSX parse attempts.
    fs::write(project.path().join("invalid.ts"), "export const = ;\n").unwrap();

    project
}

fn run_fta_with_status(project: &std::path::Path, args: &[&str]) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project)
        .args(args)
        .output()
        .unwrap();
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
        output.status.code(),
    )
}

fn run_fta(project: &std::path::Path, args: &[&str]) -> (String, String, bool) {
    let (stdout, stderr, code) = run_fta_with_status(project, args);
    (stdout, stderr, code == Some(0))
}

#[test]
fn suppresses_warnings_for_files_excluded_by_line_count_and_failed_retry() {
    let project = setup_warning_project();
    let (stdout, stderr, ok) = run_fta(
        project.path(),
        &["--exclude-under", "6", "--output-limit", "10"],
    );

    assert!(ok, "{stderr}");
    assert!(stdout.contains("long_jsx.ts"), "{stdout}");
    assert!(stdout.contains("complex.ts"), "{stdout}");
    assert!(!stdout.contains("short_jsx.ts"), "{stdout}");

    assert!(
        stderr.contains("long_jsx.ts") && stderr.contains("was interpreted as"),
        "expected language warning for displayed long_jsx.ts, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("short_jsx.ts"),
        "expected no warning for exclude_under-filtered short_jsx.ts, got:\n{stderr}"
    );
    assert!(
        stderr.contains("Failed to analyze") && stderr.contains("invalid.ts"),
        "expected parse-failure warning for invalid.ts, got:\n{stderr}"
    );
    assert!(
        !stderr
            .lines()
            .any(|line| line.contains("invalid.ts") && line.contains("was interpreted as")),
        "expected no misleading language-fallback warning for unparseable invalid.ts, got:\n{stderr}"
    );
}

#[test]
fn emits_excluded_short_file_warning_when_exclude_under_includes_it() {
    let project = setup_warning_project();
    let (stdout, stderr, ok) = run_fta(
        project.path(),
        &["--exclude-under", "0", "--output-limit", "10"],
    );

    assert!(ok, "{stderr}");
    assert!(stdout.contains("short_jsx.ts"), "{stdout}");
    assert!(stdout.contains("long_jsx.ts"), "{stdout}");
    assert!(
        stderr.contains("short_jsx.ts") && stderr.contains("was interpreted as"),
        "expected warning for displayed short_jsx.ts, got:\n{stderr}"
    );
    assert!(
        stderr.contains("long_jsx.ts") && stderr.contains("was interpreted as"),
        "expected warning for displayed long_jsx.ts, got:\n{stderr}"
    );
}

#[test]
fn silences_warnings_for_files_truncated_by_table_output_limit() {
    let project = setup_warning_project();
    let (stdout, stderr, ok) = run_fta(
        project.path(),
        &["--exclude-under", "6", "--output-limit", "1"],
    );

    assert!(ok, "{stderr}");
    assert!(stdout.contains("complex.ts"), "{stdout}");
    assert!(!stdout.contains("long_jsx.ts"), "{stdout}");
    assert!(
        !stderr.contains("long_jsx.ts"),
        "expected no warning for output_limit-truncated long_jsx.ts, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("short_jsx.ts"),
        "expected no warning for exclude_under-filtered short_jsx.ts, got:\n{stderr}"
    );
    assert!(
        stderr.contains("Failed to analyze") && stderr.contains("invalid.ts"),
        "expected parse-failure warning for invalid.ts, got:\n{stderr}"
    );

    let (zero_stdout, zero_stderr, zero_ok) = run_fta(
        project.path(),
        &["--exclude-under", "6", "--output-limit", "0"],
    );
    assert!(zero_ok, "{zero_stderr}");
    assert!(!zero_stdout.contains("complex.ts"), "{zero_stdout}");
    assert!(!zero_stderr.contains("long_jsx.ts"), "{zero_stderr}");
    assert!(
        zero_stderr.contains("Failed to analyze") && zero_stderr.contains("invalid.ts"),
        "expected parse-failure warning with output_limit=0, got:\n{zero_stderr}"
    );
    assert!(
        !zero_stderr
            .lines()
            .any(|line| line.contains("invalid.ts") && line.contains("was interpreted as")),
        "{zero_stderr}"
    );
}

#[test]
fn keeps_warnings_for_displayed_files_in_json_and_csv_despite_output_limit() {
    let project = setup_warning_project();

    let (json_stdout, json_stderr, json_ok) = run_fta(
        project.path(),
        &["--json", "--exclude-under", "6", "--output-limit", "1"],
    );
    assert!(json_ok, "{json_stderr}");
    let parsed: serde_json::Value = serde_json::from_str(&json_stdout).unwrap();
    let names: Vec<&str> = parsed
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["file_name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"long_jsx.ts"), "{json_stdout}");
    assert!(names.contains(&"complex.ts"), "{json_stdout}");
    assert!(!names.contains(&"short_jsx.ts"), "{json_stdout}");
    assert!(
        json_stderr.contains("long_jsx.ts") && json_stderr.contains("was interpreted as"),
        "expected warning for long_jsx.ts in JSON mode, got:\n{json_stderr}"
    );
    assert!(!json_stderr.contains("short_jsx.ts"), "{json_stderr}");
    assert!(
        json_stderr.contains("Failed to analyze") && json_stderr.contains("invalid.ts"),
        "{json_stderr}"
    );
    assert!(
        !json_stderr
            .lines()
            .any(|line| line.contains("invalid.ts") && line.contains("was interpreted as")),
        "{json_stderr}"
    );

    let (csv_stdout, csv_stderr, csv_ok) = run_fta(
        project.path(),
        &[
            "--format",
            "csv",
            "--exclude-under",
            "6",
            "--output-limit",
            "1",
        ],
    );
    assert!(csv_ok, "{csv_stderr}");
    assert!(csv_stdout.contains("long_jsx.ts"), "{csv_stdout}");
    assert!(csv_stdout.contains("complex.ts"), "{csv_stdout}");
    assert!(!csv_stdout.contains("short_jsx.ts"), "{csv_stdout}");
    assert!(
        csv_stderr.contains("long_jsx.ts") && csv_stderr.contains("was interpreted as"),
        "expected warning for long_jsx.ts in CSV mode, got:\n{csv_stderr}"
    );
    assert!(!csv_stderr.contains("short_jsx.ts"), "{csv_stderr}");
    assert!(
        csv_stderr.contains("Failed to analyze") && csv_stderr.contains("invalid.ts"),
        "{csv_stderr}"
    );
    assert!(
        !csv_stderr
            .lines()
            .any(|line| line.contains("invalid.ts") && line.contains("was interpreted as")),
        "{csv_stderr}"
    );
}

#[test]
fn suppress_warnings_flag_silences_all_warnings_across_formats() {
    let project = setup_warning_project();

    for args in [
        vec![
            "--exclude-under",
            "0",
            "--output-limit",
            "10",
            "--suppress-warnings",
        ],
        vec!["--json", "--exclude-under", "0", "--suppress-warnings"],
        vec![
            "--format",
            "csv",
            "--exclude-under",
            "0",
            "--suppress-warnings",
        ],
    ] {
        let (stdout, stderr, ok) = run_fta(project.path(), &args);
        assert!(ok, "args={args:?}, stderr={stderr}");
        assert!(
            stderr.trim().is_empty(),
            "expected empty stderr with --suppress-warnings for {args:?}, got:\n{stderr}"
        );
        assert!(
            stdout.contains("long_jsx.ts"),
            "args={args:?}, stdout={stdout}"
        );
    }
}

#[test]
fn emits_warnings_before_exiting_on_score_cap_breach() {
    let project = setup_warning_project();
    let (stdout, stderr, code) = run_fta_with_status(
        project.path(),
        &[
            "--score-cap",
            "25",
            "--exclude-under",
            "6",
            "--output-limit",
            "1",
        ],
    );

    assert_eq!(code, Some(1), "stderr={stderr}");
    assert!(
        stdout.is_empty(),
        "expected empty stdout on score cap breach, got:\n{stdout}"
    );
    assert!(
        stderr.contains("Failed to analyze") && stderr.contains("invalid.ts"),
        "expected parse-failure warning for invalid.ts on breach, got:\n{stderr}"
    );
    assert!(
        stderr.contains("long_jsx.ts") && stderr.contains("was interpreted as"),
        "expected language warning for non-excluded long_jsx.ts on breach, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("short_jsx.ts"),
        "expected no warning for exclude_under-filtered short_jsx.ts on breach, got:\n{stderr}"
    );
    assert!(
        !stderr
            .lines()
            .any(|line| line.contains("invalid.ts") && line.contains("was interpreted as")),
        "expected no misleading language-fallback warning for invalid.ts on breach, got:\n{stderr}"
    );
    assert!(
        stderr.contains("File complex.ts has a score of")
            && stderr.contains("beyond the score cap of 25, exiting."),
        "expected score cap breach message, got:\n{stderr}"
    );
    let breach_pos = stderr.find("beyond the score cap of 25, exiting.").unwrap();
    let parse_pos = stderr.find("Failed to analyze").unwrap();
    let lang_pos = stderr.find("was interpreted as").unwrap();
    assert!(
        parse_pos < breach_pos && lang_pos < breach_pos,
        "expected warnings before score cap breach message, got:\n{stderr}"
    );
}

#[test]
fn suppress_warnings_silences_warnings_but_keeps_score_cap_breach_message() {
    let project = setup_warning_project();
    let (stdout, stderr, code) = run_fta_with_status(
        project.path(),
        &[
            "--score-cap",
            "25",
            "--exclude-under",
            "0",
            "--suppress-warnings",
        ],
    );

    assert_eq!(code, Some(1), "stderr={stderr}");
    assert!(
        stdout.is_empty(),
        "expected empty stdout on score cap breach, got:\n{stdout}"
    );
    assert!(
        !stderr.contains("Failed to analyze"),
        "expected parse warning to be suppressed, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("was interpreted as"),
        "expected language warning to be suppressed, got:\n{stderr}"
    );
    assert!(
        stderr.contains("File complex.ts has a score of")
            && stderr.contains("beyond the score cap of 25, exiting."),
        "expected score cap breach message even with --suppress-warnings, got:\n{stderr}"
    );
}
