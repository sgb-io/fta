use crate::structs::{AnalysisResult, FileData, FileWarning, FtaConfigResolved};
use crate::utils::check_score_cap_breach;
use ignore::DirEntry;

pub fn walk_and_analyze_files<I, P, V>(
    entries: I,
    repo_path: &String,
    config: &FtaConfigResolved,
    process_entry: P,
    is_valid: V,
) -> AnalysisResult
where
    I: Iterator<Item = Result<DirEntry, ignore::Error>>,
    P: Fn(
        DirEntry,
        &String,
        &FtaConfigResolved,
    ) -> (Option<FileData>, Option<FileWarning>, Option<String>),
    V: Fn(&String, &DirEntry, &FtaConfigResolved) -> bool,
{
    let mut findings = Vec::new();
    let mut analyzed_count = 0;
    let mut file_warnings = Vec::new();
    let mut parse_warnings = Vec::new();
    let mut score_cap_breach = None;

    for entry in entries
        // 1. Were we able to successfully read the DirEntry & is it a file?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().map(|ft| ft.is_file()).unwrap_or(false))
        // 2. Is the file considered valid according to our basic requirements plus user configuration?
        .filter(|entry| is_valid(repo_path, entry, config))
    {
        // 3. Analyze each file and defer warnings until output filtering decides what is shown
        let (file_data, file_warning, parse_warning) = process_entry(entry, repo_path, config);

        if let Some(warning) = parse_warning {
            parse_warnings.push(warning);
        }

        if let Some(data) = file_data {
            analyzed_count += 1;
            if score_cap_breach.is_none() {
                score_cap_breach =
                    check_score_cap_breach(&data.file_name, data.fta_score, config.score_cap);
            }
            if data.line_count > config.exclude_under {
                if let Some(warning) = file_warning {
                    file_warnings.push(warning);
                }
                findings.push(data);
            }
        }
    }

    AnalysisResult {
        findings,
        analyzed_count,
        file_warnings,
        parse_warnings,
        score_cap_breach,
    }
}
