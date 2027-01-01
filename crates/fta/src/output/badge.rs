use crate::structs::FileData;
use crate::utils::get_assessment;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeFormat {
    Svg,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeMetric {
    Worst,
    Average,
    Median,
}

impl BadgeMetric {
    pub fn label(self) -> &'static str {
        match self {
            BadgeMetric::Worst => "FTA score (worst)",
            BadgeMetric::Average => "FTA score (average)",
            BadgeMetric::Median => "FTA score (median)",
        }
    }

    pub fn compute(self, findings: &[FileData]) -> Option<f64> {
        if findings.is_empty() {
            return None;
        }

        match self {
            BadgeMetric::Worst => findings.iter().map(|f| f.fta_score).reduce(f64::max),
            BadgeMetric::Average => {
                let sum: f64 = findings.iter().map(|f| f.fta_score).sum();
                Some(sum / findings.len() as f64)
            }
            BadgeMetric::Median => {
                let mut scores: Vec<f64> = findings.iter().map(|f| f.fta_score).collect();
                scores.sort_unstable_by(f64::total_cmp);
                let mid = scores.len() / 2;
                if scores.len() % 2 == 1 {
                    Some(scores[mid])
                } else {
                    Some((scores[mid - 1] + scores[mid]) / 2.0)
                }
            }
        }
    }
}

/// Maps an optional FTA score to `(svg_hex_color, shields_color_name)`.
pub fn badge_colors(score: Option<f64>) -> (&'static str, &'static str) {
    match score {
        None => ("#9f9f9f", "lightgrey"),
        Some(value) => match get_assessment(value).as_str() {
            "OK" => ("#4c1", "brightgreen"),
            "Could be better" => ("#dfb317", "yellow"),
            _ => ("#e05d44", "red"),
        },
    }
}

fn xml_escape(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn estimate_text_width(text: &str) -> usize {
    let raw: f64 = text
        .chars()
        .map(|ch| match ch {
            'i' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 3.5,
            ' ' | '(' | ')' | '-' | 'f' | 'j' | 'r' | 't' => 4.5,
            'm' | 'w' | 'M' | 'W' => 9.5,
            ch if ch.is_ascii_uppercase() => 8.0,
            _ => 6.8,
        })
        .sum();
    (raw.ceil() as usize) + 14
}

fn badge_id_suffix(label: &str, message: &str) -> String {
    // Deterministic FNV-1a 64-bit hash so inlined SVGs with different metrics/values
    // do not collide on linearGradient/clipPath IDs.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in label
        .bytes()
        .chain(std::iter::once(0))
        .chain(message.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub fn render_badge_svg(label: &str, message: &str, hex_color: &str) -> String {
    let label_width = estimate_text_width(label);
    let message_width = estimate_text_width(message);
    let total_width = label_width + message_width;

    let label_x = (label_width as f64 / 2.0 * 10.0).round() as usize;
    let message_x = ((label_width as f64 + message_width as f64 / 2.0) * 10.0).round() as usize;

    let escaped_label = xml_escape(label);
    let escaped_message = xml_escape(message);
    let escaped_color = xml_escape(hex_color);
    let aria_label = format!("{escaped_label}: {escaped_message}");
    let id_suffix = badge_id_suffix(label, message);
    let grad_id = format!("s-{id_suffix}");
    let clip_id = format!("r-{id_suffix}");

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{total_width}" height="20" role="img" aria-label="{aria_label}"><title>{aria_label}</title><linearGradient id="{grad_id}" x2="0" y2="100%"><stop offset="0" stop-color="#bbb" stop-opacity=".1"/><stop offset="1" stop-opacity=".1"/></linearGradient><clipPath id="{clip_id}"><rect width="{total_width}" height="20" rx="3" fill="#fff"/></clipPath><g clip-path="url(#{clip_id})"><rect width="{label_width}" height="20" fill="#555"/><rect x="{label_width}" width="{message_width}" height="20" fill="{escaped_color}"/><rect width="{total_width}" height="20" fill="url(#{grad_id})"/></g><g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" text-rendering="geometricPrecision" font-size="110"><text aria-hidden="true" x="{label_x}" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)">{escaped_label}</text><text x="{label_x}" y="140" transform="scale(.1)">{escaped_label}</text><text aria-hidden="true" x="{message_x}" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)">{escaped_message}</text><text x="{message_x}" y="140" transform="scale(.1)">{escaped_message}</text></g></svg>"##
    )
}

#[derive(Serialize)]
struct ShieldsEndpoint<'a> {
    #[serde(rename = "schemaVersion")]
    schema_version: u8,
    label: &'a str,
    message: &'a str,
    color: &'a str,
}

pub fn render_badge_json(label: &str, message: &str, color: &str) -> String {
    let payload = ShieldsEndpoint {
        schema_version: 1,
        label,
        message,
        color,
    };
    serde_json::to_string(&payload).expect("serializing shields.io badge JSON cannot fail")
}

pub fn generate_badge_output(
    findings: &[FileData],
    metric: BadgeMetric,
    format: BadgeFormat,
) -> String {
    let score = metric.compute(findings);
    let label = metric.label();
    let message = score
        .map(|s| format!("{s:.2}"))
        .unwrap_or_else(|| "-".to_string());
    let (svg_hex, shields_name) = badge_colors(score);

    match format {
        BadgeFormat::Svg => render_badge_svg(label, &message, svg_hex),
        BadgeFormat::Json => render_badge_json(label, &message, shields_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structs::HalsteadMetrics;

    fn make_finding(name: &str, score: f64) -> FileData {
        FileData {
            file_name: name.to_string(),
            cyclo: 1,
            halstead: HalsteadMetrics {
                uniq_operators: 1,
                uniq_operands: 1,
                total_operators: 1,
                total_operands: 1,
                program_length: 2,
                vocabulary_size: 2,
                volume: 2.0,
                difficulty: 1.0,
                effort: 2.0,
                time: 0.1,
                bugs: 0.01,
            },
            line_count: 10,
            fta_score: score,
            assessment: get_assessment(score),
        }
    }

    #[test]
    fn metric_labels_match_spec() {
        assert_eq!(BadgeMetric::Worst.label(), "FTA score (worst)");
        assert_eq!(BadgeMetric::Average.label(), "FTA score (average)");
        assert_eq!(BadgeMetric::Median.label(), "FTA score (median)");
    }

    #[test]
    fn metric_compute_empty_returns_none() {
        let empty: Vec<FileData> = Vec::new();
        assert_eq!(BadgeMetric::Worst.compute(&empty), None);
        assert_eq!(BadgeMetric::Average.compute(&empty), None);
        assert_eq!(BadgeMetric::Median.compute(&empty), None);
    }

    #[test]
    fn metric_compute_single_item() {
        let single = vec![make_finding("a.ts", 42.5)];
        assert_eq!(BadgeMetric::Worst.compute(&single), Some(42.5));
        assert_eq!(BadgeMetric::Average.compute(&single), Some(42.5));
        assert_eq!(BadgeMetric::Median.compute(&single), Some(42.5));
    }

    #[test]
    fn metric_compute_odd_unsorted() {
        let findings = vec![
            make_finding("b.ts", 70.0),
            make_finding("a.ts", 20.0),
            make_finding("c.ts", 50.0),
        ];
        assert_eq!(BadgeMetric::Worst.compute(&findings), Some(70.0));
        let avg = BadgeMetric::Average.compute(&findings).unwrap();
        assert!((avg - (140.0 / 3.0)).abs() < 1e-9);
        assert_eq!(BadgeMetric::Median.compute(&findings), Some(50.0));
    }

    #[test]
    fn metric_compute_even_unsorted() {
        let findings = vec![
            make_finding("d.ts", 80.0),
            make_finding("a.ts", 20.0),
            make_finding("c.ts", 60.0),
            make_finding("b.ts", 40.0),
        ];
        assert_eq!(BadgeMetric::Worst.compute(&findings), Some(80.0));
        assert_eq!(BadgeMetric::Average.compute(&findings), Some(50.0));
        assert_eq!(BadgeMetric::Median.compute(&findings), Some(50.0));
    }

    #[test]
    fn badge_colors_respect_assessment_boundaries() {
        assert_eq!(badge_colors(None), ("#9f9f9f", "lightgrey"));
        assert_eq!(badge_colors(Some(0.0)), ("#4c1", "brightgreen"));
        assert_eq!(badge_colors(Some(50.0)), ("#4c1", "brightgreen"));
        assert_eq!(badge_colors(Some(50.1)), ("#dfb317", "yellow"));
        assert_eq!(badge_colors(Some(60.0)), ("#dfb317", "yellow"));
        assert_eq!(badge_colors(Some(60.1)), ("#e05d44", "red"));
    }

    #[test]
    fn render_svg_is_accessible_and_xml_escaped() {
        let svg = render_badge_svg("FTA <score> & \"test\"", "a'b", "#4c1");
        assert!(svg.starts_with("<svg "));
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains(r#"role="img""#));
        assert!(svg.contains(r#"aria-label="FTA &lt;score&gt; &amp; &quot;test&quot;: a&#39;b""#));
        assert!(svg.contains("<title>FTA &lt;score&gt; &amp; &quot;test&quot;: a&#39;b</title>"));
        assert!(svg.contains(r##"fill="#4c1""##));
        assert!(!svg.contains("<score>"));
    }

    #[test]
    fn render_json_matches_shields_endpoint_schema() {
        let json = render_badge_json("FTA score (worst)", "45.2", "brightgreen");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["schemaVersion"], 1);
        assert_eq!(parsed["label"], "FTA score (worst)");
        assert_eq!(parsed["message"], "45.2");
        assert_eq!(parsed["color"], "brightgreen");
    }

    #[test]
    fn generate_badge_output_handles_empty_and_metrics() {
        let empty: Vec<FileData> = Vec::new();
        let empty_svg = generate_badge_output(&empty, BadgeMetric::Worst, BadgeFormat::Svg);
        assert!(empty_svg.contains("FTA score (worst): -"));
        assert!(empty_svg.contains("#9f9f9f"));

        let empty_json = generate_badge_output(&empty, BadgeMetric::Median, BadgeFormat::Json);
        let parsed: serde_json::Value = serde_json::from_str(&empty_json).unwrap();
        assert_eq!(parsed["schemaVersion"], 1);
        assert_eq!(parsed["label"], "FTA score (median)");
        assert_eq!(parsed["message"], "-");
        assert_eq!(parsed["color"], "lightgrey");

        let findings = vec![
            make_finding("low.ts", 30.0),
            make_finding("mid.ts", 55.0),
            make_finding("high.ts", 65.0),
        ];
        let avg_json = generate_badge_output(&findings, BadgeMetric::Average, BadgeFormat::Json);
        let parsed: serde_json::Value = serde_json::from_str(&avg_json).unwrap();
        assert_eq!(parsed["label"], "FTA score (average)");
        assert_eq!(parsed["message"], "50.00");
        assert_eq!(parsed["color"], "brightgreen");

        let worst_svg = generate_badge_output(&findings, BadgeMetric::Worst, BadgeFormat::Svg);
        assert!(worst_svg.contains("FTA score (worst): 65.00"));
        assert!(worst_svg.contains("#e05d44"));

        let median_svg = generate_badge_output(&findings, BadgeMetric::Median, BadgeFormat::Svg);
        assert!(median_svg.contains("FTA score (median): 55.00"));
        assert!(median_svg.contains("#dfb317"));

        let worst_id = badge_id_suffix(BadgeMetric::Worst.label(), "65.00");
        let median_id = badge_id_suffix(BadgeMetric::Median.label(), "55.00");
        assert_ne!(worst_id, median_id);
        assert!(worst_svg.contains(&format!(r#"id="s-{worst_id}""#)));
        assert!(worst_svg.contains(&format!(r#"id="r-{worst_id}""#)));
        assert!(median_svg.contains(&format!(r#"id="s-{median_id}""#)));
        assert!(median_svg.contains(&format!(r#"id="r-{median_id}""#)));

        // At threshold boundaries, two decimals keep text and color consistent.
        let slightly_over = vec![make_finding("edge.ts", 50.04)];
        let edge_json =
            generate_badge_output(&slightly_over, BadgeMetric::Worst, BadgeFormat::Json);
        let edge_parsed: serde_json::Value = serde_json::from_str(&edge_json).unwrap();
        assert_eq!(edge_parsed["message"], "50.04");
        assert_eq!(edge_parsed["color"], "yellow");
    }
}
