pub mod config;
mod cyclo;
mod halstead;
pub mod parse;
mod structs;
mod utils;
mod walk;

#[cfg(feature = "use_output")]
pub mod output;

use ignore::DirEntry;
use ignore::WalkBuilder;
use log::debug;
use log::warn;
use std::collections::HashSet;
use std::env;
use std::fs;
pub use structs::{AnalysisResult, FileWarning, ScoreCapBreach};
use structs::{FileData, FtaConfigResolved, HalsteadMetrics};
use swc_ecma_ast::Module;
use swc_ecma_parser::error::Error;
pub use utils::exit_for_score_cap_breach;
use utils::{format_language_warning, get_assessment, is_valid_file};
use walk::walk_and_analyze_files;

pub fn analyze_file(module: &Module, line_count: usize) -> (usize, HalsteadMetrics, f64) {
    let cyclo = cyclo::cyclomatic_complexity(module);
    let halstead_metrics = halstead::analyze_module(module);

    let fta_score = calculate_fta_score(halstead_metrics.vocabulary_size, cyclo, line_count);

    (cyclo, halstead_metrics, fta_score)
}

/// Combines the individual metrics into a single score, where lower is better.
///
/// Increasing any one input while the others stay the same must never lower the score.
fn calculate_fta_score(vocabulary_size: usize, cyclo: usize, line_count: usize) -> f64 {
    // Scales the line count to keep scores in their established range, so that the
    // assessment thresholds remain meaningful. Chosen so that the typical file with a
    // cyclomatic complexity of 3 or more scores about the same as it did when the line
    // count was divided by `ln(cyclo)`, based on a sample of open source packages.
    const LINE_COUNT_DIVISOR: f64 = 2.5;

    let vocab_float = vocabulary_size as f64;
    let cyclo_float = cyclo as f64;
    let factor = line_count as f64 / LINE_COUNT_DIVISOR;

    // Normalization formula based on original research
    // Originates from codehawk-cli
    let absolute_fta_score =
        171.0 - 5.2 * vocab_float.ln() - 0.23 * cyclo_float - 16.2 * factor.ln();
    let fta_score = 100.0 - ((absolute_fta_score * 100.0) / 171.0);

    fta_score.max(0.0)
}

fn analyze_parsed_code(file_name: String, module: Module, line_count: usize) -> FileData {
    let (cyclo, halstead, fta_score) = analyze_file(&module, line_count);
    debug!("{} cyclo: {}, halstead: {:?}", file_name, cyclo, halstead);

    FileData {
        file_name,
        cyclo,
        halstead,
        fta_score,
        line_count,
        assessment: get_assessment(fta_score),
    }
}

fn collect_results(
    entry: &DirEntry,
    repo_path: &str,
    module: Module,
    line_count: usize,
) -> FileData {
    // Parse the source code and run the analysis
    let file_name = entry
        .path()
        .strip_prefix(repo_path)
        .unwrap()
        .display()
        .to_string();
    analyze_parsed_code(file_name, module, line_count)
}

fn do_analysis(
    entry: &DirEntry,
    repo_path: &str,
    config: &FtaConfigResolved,
    source_code: &str,
    use_tsx: bool,
) -> Result<FileData, Error> {
    let (result, line_count) = parse::parse_module(source_code, use_tsx, config.include_comments);

    match result {
        Ok(module) => Ok(collect_results(entry, repo_path, module, line_count)),
        Err(err) => Err(err),
    }
}

fn process_entry_with_warnings(
    entry: DirEntry,
    repo_path: &String,
    config: &FtaConfigResolved,
) -> (Option<FileData>, Option<FileWarning>, Option<String>) {
    let file_name = entry.path().display().to_string();
    let source_code = match fs::read_to_string(&file_name) {
        Ok(code) => code,
        Err(_) => return (None, None, None),
    };

    let file_extension = entry
        .path()
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default()
        .to_string();
    let use_tsx = file_extension == "tsx" || file_extension == "jsx";

    match do_analysis(&entry, repo_path, config, &source_code, use_tsx) {
        Ok(data) => (Some(data), None, None),
        Err(_) => match do_analysis(&entry, repo_path, config, &source_code, !use_tsx) {
            Ok(data) => {
                let warning = FileWarning {
                    file_name: data.file_name.clone(),
                    message: format_language_warning(&file_name, use_tsx),
                };
                (Some(data), Some(warning), None)
            }
            Err(err) => (
                None,
                None,
                Some(format!("Failed to analyze {}: {:?}", file_name, err)),
            ),
        },
    }
}

fn init_logger() {
    let mut builder = env_logger::Builder::new();

    // Check if debug mode is enabled using an environment variable
    if env::var("DEBUG").is_ok() {
        builder.filter_level(log::LevelFilter::Debug);
    } else {
        builder.filter_level(log::LevelFilter::Info);
    }
    builder.init();
}

/// Selects warnings for displayed files plus parse failures unless suppressed.
pub fn select_warnings<'a>(
    analysis: &'a AnalysisResult,
    displayed_files: &[FileData],
    suppress_warnings: bool,
) -> Vec<&'a str> {
    if suppress_warnings {
        return Vec::new();
    }

    if analysis.file_warnings.is_empty() {
        return analysis.parse_warnings.iter().map(String::as_str).collect();
    }

    let displayed_names: HashSet<&str> = displayed_files
        .iter()
        .map(|file| file.file_name.as_str())
        .collect();

    analysis
        .file_warnings
        .iter()
        .filter(|warning| displayed_names.contains(warning.file_name.as_str()))
        .map(|warning| warning.message.as_str())
        .chain(analysis.parse_warnings.iter().map(String::as_str))
        .collect()
}

/// Emits selected warnings through the logger.
pub fn emit_warnings(
    analysis: &AnalysisResult,
    displayed_files: &[FileData],
    suppress_warnings: bool,
) {
    for message in select_warnings(analysis, displayed_files, suppress_warnings) {
        warn!("{}", message);
    }
}

pub fn analyze(repo_path: &String, config: &FtaConfigResolved) -> Vec<FileData> {
    analyze_with_count(repo_path, config).0
}

/// Returns filtered findings, the analyzed count before filtering, and deferred warnings.
pub fn analyze_with_warnings(repo_path: &String, config: &FtaConfigResolved) -> AnalysisResult {
    init_logger();

    let walk = WalkBuilder::new(repo_path)
        .git_ignore(true)
        .git_exclude(true)
        .standard_filters(true)
        .build();

    walk_and_analyze_files(
        walk,
        repo_path,
        config,
        process_entry_with_warnings,
        is_valid_file,
    )
}

/// Returns the filtered findings and the number of files successfully analyzed before filtering.
pub fn analyze_with_count(
    repo_path: &String,
    config: &FtaConfigResolved,
) -> (Vec<FileData>, usize) {
    let result = analyze_with_warnings(repo_path, config);
    emit_warnings(&result, &result.findings, false);
    if let Some(breach) = &result.score_cap_breach {
        exit_for_score_cap_breach(breach);
    }
    (result.findings, result.analyzed_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ignore::WalkBuilder;
    use std::fs;

    fn analyze_source(source: &str) -> (usize, HalsteadMetrics, f64) {
        let (module, line_count) = parse::parse_module(source, false, false);
        analyze_file(&module.unwrap(), line_count)
    }

    #[test]
    fn adding_a_branch_does_not_improve_the_score() {
        // Reproduction from https://github.com/sgb-io/fta/issues/342
        let fewer = r#"export function label(value: number) {
  let result = "pending";
  if (value > 0) result = "positive";
  if (value < 0) result = "negative";
  result = "zero";
  return result;
}"#;
        let more = fewer.replace(
            "  result = \"zero\"",
            "  if (value === 0) result = \"zero\"",
        );

        let (fewer_cyclo, _, fewer_score) = analyze_source(fewer);
        let (more_cyclo, _, more_score) = analyze_source(&more);

        assert_eq!((fewer_cyclo, more_cyclo), (3, 4));
        assert!(more_score > fewer_score);
    }

    #[test]
    fn score_never_improves_when_a_single_metric_increases() {
        for line_count in [5, 20, 100, 1000] {
            for cyclo in 1..=150 {
                for vocabulary_size in [5, 50, 500] {
                    let score = calculate_fta_score(vocabulary_size, cyclo, line_count);

                    assert!(calculate_fta_score(vocabulary_size + 1, cyclo, line_count) >= score);
                    assert!(calculate_fta_score(vocabulary_size, cyclo + 1, line_count) >= score);
                    assert!(calculate_fta_score(vocabulary_size, cyclo, line_count + 1) >= score);
                }
            }
        }
    }

    #[test]
    fn score_does_not_jump_between_low_cyclomatic_complexities() {
        for cyclo in 1..=4 {
            let increase =
                calculate_fta_score(50, cyclo + 1, 300) - calculate_fta_score(50, cyclo, 300);
            assert!(increase > 0.0 && increase < 1.0);
        }
    }

    #[test]
    fn line_count_affects_the_score_of_files_without_branches() {
        assert!(calculate_fta_score(50, 1, 300) > calculate_fta_score(50, 1, 30));
    }

    #[test]
    fn score_is_zero_when_there_is_nothing_to_measure() {
        assert_eq!(calculate_fta_score(0, 1, 0), 0.0);
        assert_eq!(calculate_fta_score(0, 1, 10), 0.0);
        assert_eq!(calculate_fta_score(10, 1, 0), 0.0);
    }

    fn sample_file(file_name: &str, line_count: usize) -> FileData {
        FileData {
            file_name: file_name.to_string(),
            cyclo: 1,
            halstead: HalsteadMetrics {
                uniq_operators: 1,
                uniq_operands: 1,
                total_operators: 1,
                total_operands: 1,
                program_length: 2,
                vocabulary_size: 2,
                volume: 1.0,
                difficulty: 1.0,
                effort: 1.0,
                time: 1.0,
                bugs: 0.0,
            },
            line_count,
            fta_score: 1.0,
            assessment: "OK".to_string(),
        }
    }

    #[test]
    fn select_warnings_filters_displayed_files_and_respects_suppress_flag() {
        let displayed = sample_file("shown.ts", 10);
        let analysis = AnalysisResult {
            findings: vec![sample_file("shown.ts", 10), sample_file("hidden.ts", 10)],
            analyzed_count: 2,
            file_warnings: vec![
                FileWarning {
                    file_name: "shown.ts".to_string(),
                    message: "warn shown".to_string(),
                },
                FileWarning {
                    file_name: "hidden.ts".to_string(),
                    message: "warn hidden".to_string(),
                },
            ],
            parse_warnings: vec!["Failed to analyze invalid.ts".to_string()],
            score_cap_breach: None,
        };

        assert_eq!(
            select_warnings(&analysis, &[displayed], false),
            vec!["warn shown", "Failed to analyze invalid.ts"]
        );
        assert!(select_warnings(&analysis, &[], true).is_empty());

        let parse_only = AnalysisResult {
            findings: Vec::new(),
            analyzed_count: 0,
            file_warnings: Vec::new(),
            parse_warnings: vec!["Failed to analyze broken.ts".to_string()],
            score_cap_breach: None,
        };
        assert_eq!(
            select_warnings(&parse_only, &[], false),
            vec!["Failed to analyze broken.ts"]
        );
        assert!(select_warnings(&parse_only, &[], true).is_empty());
    }

    #[test]
    fn walk_and_analyze_files_defers_and_filters_file_warnings_by_exclude_under() {
        let dir = tempfile::tempdir().unwrap();
        let repo_path = dir.path().display().to_string();
        fs::write(dir.path().join("short.ts"), "").unwrap();
        fs::write(dir.path().join("long.ts"), "").unwrap();
        fs::write(dir.path().join("broken.ts"), "").unwrap();

        let config = FtaConfigResolved {
            extensions: vec![".ts".to_string()],
            exclude_under: 6,
            score_cap: 1000,
            ..Default::default()
        };
        let walk = WalkBuilder::new(&repo_path).build();

        let result = walk_and_analyze_files(
            walk,
            &repo_path,
            &config,
            |entry, _repo, _cfg| {
                let name = entry.path().file_name().unwrap().to_str().unwrap();
                match name {
                    "short.ts" => (
                        Some(sample_file(name, 3)),
                        Some(FileWarning {
                            file_name: name.to_string(),
                            message: "warn short".to_string(),
                        }),
                        None,
                    ),
                    "long.ts" => (
                        Some(sample_file(name, 10)),
                        Some(FileWarning {
                            file_name: name.to_string(),
                            message: "warn long".to_string(),
                        }),
                        None,
                    ),
                    _ => (None, None, Some("Failed to analyze broken.ts".to_string())),
                }
            },
            is_valid_file,
        );

        assert_eq!(result.analyzed_count, 2);
        assert_eq!(result.findings.len(), 1);
        assert_eq!(result.findings[0].file_name, "long.ts");
        assert_eq!(
            result.file_warnings,
            vec![FileWarning {
                file_name: "long.ts".to_string(),
                message: "warn long".to_string(),
            }]
        );
        assert_eq!(result.parse_warnings, vec!["Failed to analyze broken.ts"]);
        assert_eq!(result.score_cap_breach, None);
    }

    #[test]
    fn walk_and_analyze_files_records_first_breach_and_keeps_collecting_warnings() {
        let dir = tempfile::tempdir().unwrap();
        let repo_path = dir.path().display().to_string();
        for name in [
            "1_at_cap.ts",
            "2_short_breach.ts",
            "3_long_breach.ts",
            "4_broken.ts",
        ] {
            fs::write(dir.path().join(name), "").unwrap();
        }

        let config = FtaConfigResolved {
            extensions: vec![".ts".to_string()],
            exclude_under: 6,
            score_cap: 20,
            ..Default::default()
        };
        let walk = WalkBuilder::new(&repo_path)
            .sort_by_file_name(|a, b| a.cmp(b))
            .build();

        let result = walk_and_analyze_files(
            walk,
            &repo_path,
            &config,
            |entry, _repo, _cfg| {
                let name = entry.path().file_name().unwrap().to_str().unwrap();
                let with_score = |line_count, fta_score| {
                    let mut file = sample_file(name, line_count);
                    file.fta_score = fta_score;
                    file
                };
                match name {
                    "1_at_cap.ts" => (Some(with_score(3, 20.0)), None, None),
                    "2_short_breach.ts" => (
                        Some(with_score(3, 25.0)),
                        Some(FileWarning {
                            file_name: name.to_string(),
                            message: "warn short breach".to_string(),
                        }),
                        None,
                    ),
                    "3_long_breach.ts" => (
                        Some(with_score(10, 40.0)),
                        Some(FileWarning {
                            file_name: name.to_string(),
                            message: "warn long breach".to_string(),
                        }),
                        None,
                    ),
                    _ => (
                        None,
                        None,
                        Some("Failed to analyze 4_broken.ts".to_string()),
                    ),
                }
            },
            is_valid_file,
        );

        assert_eq!(result.analyzed_count, 3);
        assert_eq!(result.findings.len(), 1);
        assert_eq!(result.findings[0].file_name, "3_long_breach.ts");
        assert_eq!(
            result.score_cap_breach,
            Some(ScoreCapBreach {
                file_name: "2_short_breach.ts".to_string(),
                fta_score: 25.0,
                score_cap: 20,
            })
        );
        assert_eq!(
            result.file_warnings,
            vec![FileWarning {
                file_name: "3_long_breach.ts".to_string(),
                message: "warn long breach".to_string(),
            }]
        );
        assert_eq!(result.parse_warnings, vec!["Failed to analyze 4_broken.ts"]);
    }
}
