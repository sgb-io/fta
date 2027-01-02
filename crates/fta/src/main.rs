use clap::Parser;
use fta::analyze_with_warnings;
use fta::config::{get_default_config, read_config_with_default_extensions};
use fta::emit_warnings;
use fta::exit_for_score_cap_breach;
use globset::Glob;

#[cfg(feature = "use_output")]
use fta::output::{
    badge::{generate_badge_output, BadgeFormat, BadgeMetric},
    displayed_findings, generate_output_with_count,
};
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
        value_parser(["table", "csv", "json", "badge"]),
        help = "Output format (default: table)",
        conflicts_with = "json"
    )]
    format: String,

    #[cfg(feature = "use_output")]
    #[arg(
        long,
        default_value = "svg",
        value_parser(["svg", "json"]),
        help = "Badge output format when using --format badge (default: svg)"
    )]
    badge_format: String,

    #[cfg(feature = "use_output")]
    #[arg(
        long,
        default_value = "worst",
        value_parser(["worst", "average", "median"]),
        help = "Metric to display when using --format badge (default: worst)"
    )]
    badge_metric: String,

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
        help = "File extensions to analyze. Replaces the fta.json list; built-in defaults still apply unless include_default_extensions is false in fta.json or --include-default-extensions false is passed (repeat flag to pass multiple)"
    )]
    extensions: Option<Vec<String>>,

    #[arg(
        long,
        help = "Whether to include built-in default file extensions (.js, .jsx, .ts, .tsx) (default: true)"
    )]
    include_default_extensions: Option<bool>,

    #[arg(
        long,
        help = "Filename patterns or globs to exclude. Replaces the fta.json list; built-in defaults still apply (repeat flag to pass multiple)"
    )]
    exclude_filenames: Option<Vec<String>>,

    #[arg(
        long,
        help = "Directory paths to exclude. Replaces the fta.json list; built-in defaults still apply (repeat flag to pass multiple)"
    )]
    exclude_directories: Option<Vec<String>>,
}

fn validate_extension(ext: &str) -> Result<(), String> {
    if ext.trim().is_empty() {
        return Err("Invalid --extensions value: extension cannot be empty.".to_string());
    }
    if ext.trim() != ext {
        return Err(format!(
            "Invalid --extensions value '{ext}': extension cannot have leading or trailing whitespace."
        ));
    }
    if ext.contains(',') {
        return Err(format!(
            "Invalid --extensions value '{ext}': commas are not supported; repeat --extensions to pass multiple values."
        ));
    }
    if ext.contains('*') || ext.contains('?') {
        return Err(format!(
            "Invalid --extensions value '{ext}': wildcards are not supported; pass literal extension suffixes (e.g. .mjs)."
        ));
    }
    Ok(())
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
        .map_err(|err| format!("Invalid exclude_filenames pattern '{pattern}': {err}"))
}

fn apply_list_overrides(
    extensions: &mut Vec<String>,
    include_default_extensions: bool,
    exclude_filenames: &mut Vec<String>,
    exclude_directories: &mut Vec<String>,
    cli_extensions: Option<Vec<String>>,
    cli_exclude_filenames: Option<Vec<String>>,
    cli_exclude_directories: Option<Vec<String>>,
) -> Result<(), String> {
    if let Some(ref values) = cli_extensions {
        for ext in values {
            validate_extension(ext)?;
        }
    }

    let final_extensions_empty = if let Some(ref values) = cli_extensions {
        !include_default_extensions && values.is_empty()
    } else {
        !include_default_extensions && extensions.is_empty()
    };
    if final_extensions_empty {
        return Err(
            "No file extensions configured: include_default_extensions is false (via fta.json or --include-default-extensions false), so provide at least one extension in fta.json or via --extensions."
                .to_string(),
        );
    }

    let defaults = get_default_config();

    if let Some(ref values) = cli_exclude_filenames {
        for pattern in values {
            if pattern.trim().is_empty() {
                return Err(
                    "Invalid --exclude-filenames value: pattern cannot be empty.".to_string(),
                );
            }
        }
        for pattern in defaults.exclude_filenames.iter().chain(values.iter()) {
            validate_filename_glob(pattern)?;
        }
    } else {
        for pattern in exclude_filenames.iter() {
            validate_filename_glob(pattern)?;
        }
    }

    if let Some(ref values) = cli_exclude_directories {
        for dir in values {
            if dir.trim().is_empty() {
                return Err(
                    "Invalid --exclude-directories value: directory cannot be empty.".to_string(),
                );
            }
        }
    }

    if let Some(values) = cli_extensions {
        if include_default_extensions {
            *extensions = defaults.extensions;
            extensions.extend(values);
        } else {
            *extensions = values;
        }
    }

    if let Some(values) = cli_exclude_filenames {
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
    let mut config = match read_config_with_default_extensions(
        config_path,
        path_specified_by_user,
        cli.include_default_extensions,
    ) {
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
        config.include_default_extensions,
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

        let output = if format == "badge" {
            let metric = match cli.badge_metric.as_str() {
                "average" => BadgeMetric::Average,
                "median" => BadgeMetric::Median,
                _ => BadgeMetric::Worst,
            };
            let badge_format = match cli.badge_format.as_str() {
                "json" => BadgeFormat::Json,
                _ => BadgeFormat::Svg,
            };
            generate_badge_output(&analysis.findings, metric, badge_format)
        } else {
            generate_output_with_count(
                &analysis.findings,
                analysis.analyzed_count,
                format,
                start.elapsed().as_secs_f64(),
                config.output_limit,
            )
        };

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
            true,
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
            true,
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
            true,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec!["".to_string()]),
            None,
            None,
        )
        .is_err());

        assert!(apply_list_overrides(
            &mut extensions,
            true,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec!["   ".to_string()]),
            None,
            None,
        )
        .is_err());

        assert!(apply_list_overrides(
            &mut extensions,
            true,
            &mut exclude_filenames,
            &mut exclude_directories,
            None,
            Some(vec!["*.{test".to_string()]),
            None,
        )
        .is_err());

        assert!(apply_list_overrides(
            &mut extensions,
            true,
            &mut exclude_filenames,
            &mut exclude_directories,
            None,
            Some(vec![".{test".to_string()]),
            None,
        )
        .is_err());
    }

    #[test]
    fn apply_list_overrides_validates_extensions_and_preserves_multi_dot_suffixes() {
        let mut extensions = vec![".ts".to_string(), ".mts".to_string()];
        let mut exclude_filenames = vec![".story.ts".to_string()];
        let mut exclude_directories = vec!["json_dir".to_string()];

        apply_list_overrides(
            &mut extensions,
            true,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec![".foo.ts".to_string()]),
            None,
            None,
        )
        .unwrap();
        assert_eq!(extensions, vec![".js", ".jsx", ".ts", ".tsx", ".foo.ts"]);

        let before_ext = extensions.clone();
        for (bad_ext, expected) in [
            ("", "cannot be empty"),
            ("   ", "cannot be empty"),
            (" .mjs", "whitespace"),
            (".mjs ", "whitespace"),
            ("\t.mjs", "whitespace"),
            (".mjs\n", "whitespace"),
            (".mjs,.cjs", "comma"),
            ("*.mjs", "wildcard"),
            ("?.mjs", "wildcard"),
        ] {
            let err = apply_list_overrides(
                &mut extensions,
                true,
                &mut exclude_filenames,
                &mut exclude_directories,
                Some(vec![".valid.ts".to_string(), bad_ext.to_string()]),
                None,
                None,
            )
            .unwrap_err();
            assert!(
                err.contains(expected),
                "expected '{expected}' for '{bad_ext:?}', got: {err}"
            );
            assert_eq!(extensions, before_ext);
            assert_eq!(exclude_filenames, vec![".story.ts"]);
            assert_eq!(exclude_directories, vec!["json_dir"]);
        }
    }

    #[test]
    fn apply_list_overrides_rejects_empty_values_without_partial_mutation() {
        let mut extensions = vec![".ts".to_string(), ".mts".to_string()];
        let mut exclude_filenames = vec![".story.ts".to_string()];
        let mut exclude_directories = vec!["json_dir".to_string()];

        for bad_val in ["", "   "] {
            let err = apply_list_overrides(
                &mut extensions,
                true,
                &mut exclude_filenames,
                &mut exclude_directories,
                Some(vec![".mjs".to_string()]),
                Some(vec![".ignored.ts".to_string(), bad_val.to_string()]),
                None,
            )
            .unwrap_err();
            assert_eq!(
                err,
                "Invalid --exclude-filenames value: pattern cannot be empty."
            );
            assert_eq!(extensions, vec![".ts", ".mts"]);
            assert_eq!(exclude_filenames, vec![".story.ts"]);
            assert_eq!(exclude_directories, vec!["json_dir"]);

            let err = apply_list_overrides(
                &mut extensions,
                true,
                &mut exclude_filenames,
                &mut exclude_directories,
                Some(vec![".mjs".to_string()]),
                None,
                Some(vec!["generated".to_string(), bad_val.to_string()]),
            )
            .unwrap_err();
            assert_eq!(
                err,
                "Invalid --exclude-directories value: directory cannot be empty."
            );
            assert_eq!(extensions, vec![".ts", ".mts"]);
            assert_eq!(exclude_filenames, vec![".story.ts"]);
            assert_eq!(exclude_directories, vec!["json_dir"]);
        }
    }

    #[test]
    fn apply_list_overrides_validates_merged_exclude_filenames_when_cli_flag_omitted() {
        let mut extensions = vec![".ts".to_string(), ".mts".to_string()];
        let mut exclude_filenames = vec![".d.ts".to_string(), "*.{test".to_string()];
        let mut exclude_directories = vec!["json_dir".to_string()];

        let err = apply_list_overrides(
            &mut extensions,
            true,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec![".mjs".to_string()]),
            None,
            None,
        )
        .unwrap_err();
        assert!(
            err.contains("Invalid exclude_filenames pattern '*.{test'")
                && !err.contains("--exclude-filenames"),
            "unexpected error: {err}"
        );
        assert_eq!(extensions, vec![".ts", ".mts"]);
        assert_eq!(exclude_filenames, vec![".d.ts", "*.{test"]);
        assert_eq!(exclude_directories, vec!["json_dir"]);
    }

    #[test]
    fn apply_list_overrides_replaces_extensions_without_defaults_when_disabled() {
        let mut extensions = vec![".mts".to_string()];
        let mut exclude_filenames = vec![".d.ts".to_string()];
        let mut exclude_directories = vec!["/dist".to_string()];

        apply_list_overrides(
            &mut extensions,
            false,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec![".ts".to_string()]),
            None,
            None,
        )
        .unwrap();

        assert_eq!(extensions, vec![".ts"]);
        assert_eq!(exclude_filenames, vec![".d.ts"]);
        assert_eq!(exclude_directories, vec!["/dist"]);
    }

    #[test]
    fn apply_list_overrides_allows_cli_extensions_when_json_extensions_empty_and_defaults_disabled()
    {
        let mut extensions = Vec::new();
        let mut exclude_filenames = vec![".d.ts".to_string()];
        let mut exclude_directories = vec!["/dist".to_string()];

        apply_list_overrides(
            &mut extensions,
            false,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(vec![".ts".to_string(), ".tsx".to_string()]),
            None,
            None,
        )
        .unwrap();

        assert_eq!(extensions, vec![".ts", ".tsx"]);
    }

    #[test]
    fn apply_list_overrides_errors_when_defaults_disabled_and_no_extensions_configured() {
        let mut extensions = Vec::new();
        let mut exclude_filenames = vec![".d.ts".to_string()];
        let mut exclude_directories = vec!["/dist".to_string()];

        let err = apply_list_overrides(
            &mut extensions,
            false,
            &mut exclude_filenames,
            &mut exclude_directories,
            None,
            None,
            None,
        )
        .unwrap_err();
        assert!(
            err.contains("No file extensions configured")
                && err.contains("include_default_extensions"),
            "unexpected error: {err}"
        );

        let err = apply_list_overrides(
            &mut extensions,
            false,
            &mut exclude_filenames,
            &mut exclude_directories,
            Some(Vec::new()),
            None,
            None,
        )
        .unwrap_err();
        assert!(
            err.contains("No file extensions configured"),
            "unexpected error: {err}"
        );
    }
}
