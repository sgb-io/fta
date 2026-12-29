use clap::Parser;
use fta::analyze_with_warnings;
use fta::config::{get_default_config, read_config};
use fta::emit_warnings;
use fta::exit_for_score_cap_breach;
use globset::Glob;

#[cfg(feature = "use_output")]
use fta::output::{displayed_findings, generate_output_with_count};
#[cfg(feature = "use_output")]
use std::time::Instant;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
    #[arg(required = true, help = "Path to the project to analyze")]
    project: String,

    #[arg(long, short, help = "Path to config file")]
    config_path: Option<String>,

    #[arg(
        long,
        short,
        default_value = "table",
        value_parser(["table", "csv", "json"]),
        help = "Output format (default: table)",
        conflicts_with = "json"
    )]
    format: String,

    #[arg(long, help = "Output as JSON.", conflicts_with = "format")]
    json: bool,

    #[arg(
        long,
        short,
        help = "Maximum number of files to include in the table output (only applies when using table output) (default: 5000)"
    )]
    output_limit: Option<usize>,

    #[arg(
        long,
        short,
        help = "Maximum FTA score which will cause FTA to throw (default: 1000)"
    )]
    score_cap: Option<usize>,

    #[arg(
        long,
        short,
        help = "Whether to include code comments when analysing (default: false)"
    )]
    include_comments: Option<bool>,

    #[arg(
        long,
        short,
        help = "Minimum number of lines of code for files to be included in output (default: 6)"
    )]
    exclude_under: Option<usize>,

    #[arg(long, help = "Suppress all warning output")]
    suppress_warnings: bool,

    #[arg(
        long,
        help = "Additional file extensions to analyze (repeat flag to pass multiple; overrides fta.json extensions while keeping defaults)"
    )]
    extensions: Option<Vec<String>>,

    #[arg(
        long,
        help = "Additional filename patterns or globs to exclude (repeat flag to pass multiple; overrides fta.json exclude_filenames while keeping defaults)"
    )]
    exclude_filenames: Option<Vec<String>>,

    #[arg(
        long,
        help = "Additional directory paths to exclude (repeat flag to pass multiple; overrides fta.json exclude_directories while keeping defaults)"
    )]
    exclude_directories: Option<Vec<String>>,
}

fn validate_filename_glob(pattern: &str) -> Result<(), String> {
    let effective_pattern =
        if pattern.starts_with('.') && !pattern.contains('*') && !pattern.contains('?') {
            format!("*{pattern}")
        } else {
            pattern.to_string()
        };

    Glob::new(&effective_pattern)
        .map(|_| ())
        .map_err(|err| format!("Invalid --exclude-filenames pattern '{pattern}': {err}"))
}

fn apply_list_overrides(
    extensions: &mut Vec<String>,
    exclude_filenames: &mut Vec<String>,
    exclude_directories: &mut Vec<String>,
    cli_extensions: Option<Vec<String>>,
    cli_exclude_filenames: Option<Vec<String>>,
    cli_exclude_directories: Option<Vec<String>>,
) -> Result<(), String> {
    let defaults = get_default_config();

    if let Some(values) = cli_extensions {
        if values.iter().any(|ext| ext.trim().is_empty()) {
            return Err("Invalid --extensions value: extension cannot be empty.".to_string());
        }
        *extensions = defaults.extensions;
        extensions.extend(values);
    }

    if let Some(values) = cli_exclude_filenames {
        for pattern in &values {
            validate_filename_glob(pattern)?;
        }
        *exclude_filenames = defaults.exclude_filenames;
        exclude_filenames.extend(values);
    }

    if let Some(values) = cli_exclude_directories {
        *exclude_directories = defaults.exclude_directories;
        exclude_directories.extend(values);
    }

    Ok(())
}

pub fn main() {
    // Start tracking execution time
    #[cfg(feature = "use_output")]
    let start = Instant::now();

    let cli = Cli::parse();

    // Resolve the fta.json path, which can optionally be used-supplied
    let (config_path, path_specified_by_user) = match cli.config_path {
        Some(config_path_arg) => (config_path_arg, true),
        None => (format!("{}/fta.json", cli.project), false),
    };

    // Resolve the input config. Optionally adds fta.json values to the default config.
    let mut config = match read_config(config_path, path_specified_by_user) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("{}", err);
            std::process::exit(1);
        }
    };

    // Override config with CLI args where allowed + values are provided
    if let Some(value) = cli.output_limit {
        config.output_limit = value;
    }
    if let Some(value) = cli.score_cap {
        config.score_cap = value;
    }
    if let Some(value) = cli.include_comments {
        config.include_comments = value;
    }
    if let Some(value) = cli.exclude_under {
        config.exclude_under = value;
    }
    if let Err(err) = apply_list_overrides(
        &mut config.extensions,
        &mut config.exclude_filenames,
        &mut config.exclude_directories,
        cli.extensions,
        cli.exclude_filenames,
        cli.exclude_directories,
    ) {
        eprintln!("{}", err);
        std::process::exit(1);
    }

    let analysis = analyze_with_warnings(&cli.project, &config);

    if let Some(breach) = &analysis.score_cap_breach {
        emit_warnings(&analysis, &analysis.findings, cli.suppress_warnings);
        exit_for_score_cap_breach(breach);
    }

    #[cfg(feature = "use_output")]
    {
        let mut analysis = analysis;
        analysis
            .findings
            .sort_unstable_by(|a, b| b.fta_score.partial_cmp(&a.fta_score).unwrap());

        let format = if cli.json { "json" } else { &cli.format };
        let displayed = displayed_findings(&analysis.findings, format, config.output_limit);
        emit_warnings(&analysis, displayed, cli.suppress_warnings);

        let output = generate_output_with_count(
            &analysis.findings,
            analysis.analyzed_count,
            format,
            start.elapsed().as_secs_f64(),
            config.output_limit,
        );

        println!("{}", output);
    }

    #[cfg(not(feature = "use_output"))]
    emit_warnings(&analysis, &[], cli.suppress_warnings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_list_overrides_keeps_defaults_and_replaces_only_specified_lists() {
        let mut extensions = vec![".ts".to_string(), ".mts".to_string()];
        let mut exclude_filenames = vec![".d.ts".to_string(), ".story.ts".to_string()];
        let mut exclude_directories = vec!["/dist".to_string(), "old_dir".to_string()];

        apply_list_overrides(
            &mut extensions,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec![".mjs".to_string(), ".cjs".to_string()]),
            None,
            Some(vec!["generated".to_string()]),
        )
        .unwrap();

        assert_eq!(
            extensions,
            vec![".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs"]
        );
        assert_eq!(exclude_filenames, vec![".d.ts", ".story.ts"]);
        assert_eq!(
            exclude_directories,
            vec!["/dist", "/bin", "/build", "generated"]
        );
    }

    #[test]
    fn apply_list_overrides_accepts_suffix_and_brace_globs_and_rejects_bad_inputs() {
        let mut extensions = Vec::new();
        let mut exclude_filenames = vec![".d.ts".to_string(), ".story.ts".to_string()];
        let mut exclude_directories = Vec::new();

        apply_list_overrides(
            &mut extensions,
            &mut exclude_filenames,
            &mut exclude_directories,
            None,
            Some(vec![
                "*.{test,spec}.ts".to_string(),
                ".ignored.ts".to_string(),
            ]),
            None,
        )
        .unwrap();
        assert_eq!(
            exclude_filenames,
            vec![
                ".d.ts",
                ".min.js",
                ".bundle.js",
                "*.{test,spec}.ts",
                ".ignored.ts"
            ]
        );

        assert!(apply_list_overrides(
            &mut extensions,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec!["".to_string()]),
            None,
            None,
        )
        .is_err());

        assert!(apply_list_overrides(
            &mut extensions,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec!["   ".to_string()]),
            None,
            None,
        )
        .is_err());

        assert!(apply_list_overrides(
            &mut extensions,
            &mut exclude_filenames,
            &mut exclude_directories,
            None,
            Some(vec!["*.{test".to_string()]),
            None,
        )
        .is_err());

        assert!(apply_list_overrides(
            &mut extensions,
            &mut exclude_filenames,
            &mut exclude_directories,
            None,
            Some(vec![".{test".to_string()]),
            None,
        )
        .is_err());
    }
}
