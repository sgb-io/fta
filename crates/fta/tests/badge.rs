#![cfg(feature = "use_output")]

use std::fs;
use std::process::Command;

fn write_sample_project(dir: &std::path::Path) {
    let small: String = (0..8)
        .map(|i| format!("export const v{i} = {i};\n"))
        .collect();
    let medium = r#"export function compute(a: number, b: number, c: number): number {
  let result = 0;
  if (a > 0) {
    result += a * 2;
  } else if (a < 0) {
    result -= a;
  }
  if (b > 0 && c > 0) {
    result += b + c;
  }
  for (let i = 0; i < 5; i++) {
    result += i;
  }
  return result;
}
"#;
    let larger = r#"export function classify(items: number[], flag: boolean): string {
  let total = 0;
  let positives = 0;
  let negatives = 0;
  for (const item of items) {
    if (item > 0) {
      positives += 1;
      total += item;
    } else if (item < 0) {
      negatives += 1;
      total -= item;
    }
  }
  if (flag && positives > negatives) {
    return total > 10 ? "high-pos" : "low-pos";
  } else if (!flag && negatives > positives) {
    return total > 10 ? "high-neg" : "low-neg";
  } else if (positives === negatives) {
    return "balanced";
  }
  return "other";
}
"#;
    fs::write(dir.join("small.ts"), small).unwrap();
    fs::write(dir.join("medium.ts"), medium).unwrap();
    fs::write(dir.join("larger.ts"), larger).unwrap();
}

#[test]
fn badge_default_outputs_worst_svg() {
    let project = tempfile::tempdir().unwrap();
    write_sample_project(project.path());

    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--format", "badge"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let trimmed = stdout.trim();
    assert!(trimmed.starts_with("<svg "), "{trimmed}");
    assert!(trimmed.ends_with("</svg>"), "{trimmed}");
    assert!(trimmed.contains(r#"role="img""#), "{trimmed}");
    assert!(trimmed.contains("<title>FTA score (worst): "), "{trimmed}");
}

#[test]
fn badge_metrics_and_json_format_match_json_analysis() {
    let project = tempfile::tempdir().unwrap();
    write_sample_project(project.path());

    let json_output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(json_output.status.success());
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&json_output.stdout).unwrap();
    let mut scores: Vec<f64> = rows
        .iter()
        .map(|row| row["fta_score"].as_f64().unwrap())
        .collect();
    scores.sort_unstable_by(f64::total_cmp);
    assert_eq!(scores.len(), 3);

    let worst = format!("{:.2}", scores[2]);
    let average = format!("{:.2}", scores.iter().sum::<f64>() / scores.len() as f64);
    let median = format!("{:.2}", scores[1]);

    for (metric, label, expected_msg) in [
        ("worst", "FTA score (worst)", &worst),
        ("average", "FTA score (average)", &average),
        ("median", "FTA score (median)", &median),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_fta"))
            .arg(project.path())
            .args([
                "--format",
                "badge",
                "--badge-metric",
                metric,
                "--badge-format",
                "json",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let badge: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(badge["schemaVersion"], 1);
        assert_eq!(badge["label"], label);
        assert_eq!(badge["message"], expected_msg.as_str());
        assert!(
            matches!(
                badge["color"].as_str(),
                Some("brightgreen" | "yellow" | "red")
            ),
            "{badge}"
        );
    }
}

#[test]
fn badge_empty_project_outputs_grey_dash() {
    let project = tempfile::tempdir().unwrap();

    let svg_output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--format", "badge"])
        .output()
        .unwrap();
    assert!(svg_output.status.success());
    let svg = String::from_utf8(svg_output.stdout).unwrap();
    assert!(svg.contains("#9f9f9f"), "{svg}");
    assert!(svg.contains("FTA score (worst): -"), "{svg}");

    let json_output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--format", "badge", "--badge-format", "json"])
        .output()
        .unwrap();
    assert!(json_output.status.success());
    let badge: serde_json::Value = serde_json::from_slice(&json_output.stdout).unwrap();
    assert_eq!(badge["schemaVersion"], 1);
    assert_eq!(badge["label"], "FTA score (worst)");
    assert_eq!(badge["message"], "-");
    assert_eq!(badge["color"], "lightgrey");
}

#[test]
fn badge_score_cap_breach_exits_nonzero_with_empty_stdout() {
    let project = tempfile::tempdir().unwrap();
    write_sample_project(project.path());

    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--format", "badge", "--score-cap", "1"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stdout.is_empty(),
        "expected empty stdout on score-cap breach, got: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("beyond the score cap"), "{stderr}");
}

#[test]
fn badge_preserves_file_warnings_and_respects_suppress_warnings() {
    let project = tempfile::tempdir().unwrap();
    // Valid JSX inside a .ts file (10 lines): triggers language fallback warning
    // and survives the default --exclude-under 6 threshold.
    fs::write(
        project.path().join("jsx_in_ts.ts"),
        "export function render() {\n  const a = 1;\n  const b = 2;\n  const c = 3;\n  const d = 4;\n  const e = 5;\n  const f = 6;\n  const g = 7;\n  return <div>{a + b + c + d + e + f + g}</div>;\n}\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--format", "badge", "--output-limit", "0"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stdout.trim().starts_with("<svg "), "{stdout}");
    assert!(
        stderr.contains("jsx_in_ts.ts") && stderr.contains("was interpreted as"),
        "expected language fallback warning on stderr in badge mode, got:\n{stderr}"
    );

    let json_output = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args([
            "--format",
            "badge",
            "--badge-format",
            "json",
            "--output-limit",
            "0",
        ])
        .output()
        .unwrap();
    assert!(json_output.status.success());
    let badge: serde_json::Value = serde_json::from_slice(&json_output.stdout).unwrap();
    assert_eq!(badge["schemaVersion"], 1);
    let json_stderr = String::from_utf8(json_output.stderr).unwrap();
    assert!(
        json_stderr.contains("jsx_in_ts.ts") && json_stderr.contains("was interpreted as"),
        "expected language fallback warning on stderr in badge json mode, got:\n{json_stderr}"
    );

    let suppressed = Command::new(env!("CARGO_BIN_EXE_fta"))
        .arg(project.path())
        .args(["--format", "badge", "--suppress-warnings"])
        .output()
        .unwrap();
    assert!(suppressed.status.success());
    let suppressed_stderr = String::from_utf8(suppressed.stderr).unwrap();
    assert!(
        !suppressed_stderr.contains("jsx_in_ts.ts"),
        "expected --suppress-warnings to silence warning, got:\n{suppressed_stderr}"
    );
}
