#[cfg(test)]
mod tests {
    use crate::config::read_config;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_temp_file(content: &str) -> NamedTempFile {
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, "{}", content).unwrap();
        temp_file
    }

    #[test]
    fn test_read_config_with_valid_json() {
        let valid_json = r#"
    {
        "extensions": [".foo.ts"],
        "exclude_filenames": [".bar.ts"],
        "exclude_directories": ["/baz"],
        "exclude_under": 10,
        "output_limit": 2500,
        "score_cap": 500,
        "include_comments": true
    }
    "#;

        let temp_file = create_temp_file(valid_json);
        let path = temp_file.path().to_str().unwrap();
        let config = read_config(path.to_string(), false).unwrap();

        assert_eq!(
            config.extensions,
            vec![
                ".js".to_string(),
                ".jsx".to_string(),
                ".ts".to_string(),
                ".tsx".to_string(),
                ".foo.ts".to_string()
            ]
        );
        assert_eq!(
            config.exclude_filenames,
            vec![
                ".d.ts".to_string(),
                ".min.js".to_string(),
                ".bundle.js".to_string(),
                ".bar.ts".to_string()
            ]
        );
        assert_eq!(
            config.exclude_directories,
            vec![
                "/dist".to_string(),
                "/bin".to_string(),
                "/build".to_string(),
                "/baz".to_string(),
            ]
        );
        assert_eq!(config.output_limit, 2500);
        assert_eq!(config.score_cap, 500);
        assert_eq!(config.include_comments, true);
    }

    #[test]
    fn test_read_config_with_partial_json() {
        let partial_json = r#"
    {
        "extensions": [".foo.ts"],
        "exclude_filenames": [".bar.ts"]
    }
    "#;

        let temp_file = create_temp_file(partial_json);
        let path = temp_file.path().to_str().unwrap();
        let config = read_config(path.to_string(), false).unwrap();

        assert_eq!(
            config.extensions,
            vec![
                ".js".to_string(),
                ".jsx".to_string(),
                ".ts".to_string(),
                ".tsx".to_string(),
                ".foo.ts".to_string()
            ]
        );
        assert_eq!(
            config.exclude_filenames,
            vec![
                ".d.ts".to_string(),
                ".min.js".to_string(),
                ".bundle.js".to_string(),
                ".bar.ts".to_string()
            ]
        );
        assert_eq!(
            config.exclude_directories,
            vec![
                "/dist".to_string(),
                "/bin".to_string(),
                "/build".to_string(),
            ]
        );
        assert_eq!(config.output_limit, 5000);
        assert_eq!(config.score_cap, 1000);
        assert_eq!(config.include_comments, false);
    }

    #[test]
    fn test_read_config_with_nonexistent_file() {
        let nonexistent_path = "nonexistent_file.json";

        let config = read_config(nonexistent_path.to_string(), false).unwrap();

        assert_eq!(
            config.extensions,
            vec![
                ".js".to_string(),
                ".jsx".to_string(),
                ".ts".to_string(),
                ".tsx".to_string(),
            ]
        );
        assert_eq!(
            config.exclude_filenames,
            vec![
                ".d.ts".to_string(),
                ".min.js".to_string(),
                ".bundle.js".to_string(),
            ]
        );
        assert_eq!(
            config.exclude_directories,
            vec![
                "/dist".to_string(),
                "/bin".to_string(),
                "/build".to_string(),
            ]
        );
        assert_eq!(config.output_limit, 5000);
        assert_eq!(config.score_cap, 1000);
        assert_eq!(config.include_comments, false);
    }

    #[test]
    fn test_read_config_with_user_specified_file_path() {
        let valid_json = r#"
    {
        "extensions": [".foo.ts"],
        "exclude_filenames": [".bar.ts"],
        "exclude_directories": ["/baz"],
        "output_limit": 2500,
        "score_cap": 500
    }
    "#;

        let temp_file = create_temp_file(valid_json);
        let path = temp_file.path().to_str().unwrap();

        let config = read_config(path.to_string(), true).unwrap();

        assert_eq!(
            config.extensions,
            vec![
                ".js".to_string(),
                ".jsx".to_string(),
                ".ts".to_string(),
                ".tsx".to_string(),
                ".foo.ts".to_string(),
            ]
        );
        assert_eq!(
            config.exclude_filenames,
            vec![
                ".d.ts".to_string(),
                ".min.js".to_string(),
                ".bundle.js".to_string(),
                ".bar.ts".to_string(),
            ]
        );
        assert_eq!(
            config.exclude_directories,
            vec![
                "/dist".to_string(),
                "/bin".to_string(),
                "/build".to_string(),
                "/baz".to_string(),
            ]
        );
        assert_eq!(config.output_limit, 2500);
        assert_eq!(config.score_cap, 500);
        assert_eq!(config.include_comments, false);
    }

    #[test]
    fn temp_read_config_with_nonexistent_file_and_user_specified_file_path() {
        let config = read_config(String::from("nonexistent_file.json"), true);

        assert!(config.is_err(), "Expected error, got {:?}", config);
    }

    #[test]
    fn test_read_config_excludes_default_extensions_when_disabled() {
        let json = r#"
    {
        "include_default_extensions": false,
        "extensions": [".ts", ".tsx"]
    }
    "#;

        let temp_file = create_temp_file(json);
        let path = temp_file.path().to_str().unwrap();
        let config = read_config(path.to_string(), false).unwrap();

        assert!(!config.include_default_extensions);
        assert_eq!(
            config.extensions,
            vec![".ts".to_string(), ".tsx".to_string()]
        );
    }

    #[test]
    fn test_read_config_excludes_default_extensions_with_no_extensions_returns_empty() {
        let json = r#"
    {
        "include_default_extensions": false
    }
    "#;

        let temp_file = create_temp_file(json);
        let path = temp_file.path().to_str().unwrap();
        let config = read_config(path.to_string(), false).unwrap();

        assert!(!config.include_default_extensions);
        assert!(config.extensions.is_empty());
    }

    #[test]
    fn test_read_config_defaults_include_default_extensions_to_true() {
        let json = r#"
    {
        "extensions": [".mts"]
    }
    "#;

        let temp_file = create_temp_file(json);
        let path = temp_file.path().to_str().unwrap();
        let config = read_config(path.to_string(), false).unwrap();

        assert!(config.include_default_extensions);
        assert_eq!(
            config.extensions,
            vec![
                ".js".to_string(),
                ".jsx".to_string(),
                ".ts".to_string(),
                ".tsx".to_string(),
                ".mts".to_string(),
            ]
        );
    }

    #[test]
    fn test_read_config_with_default_extensions_override() {
        use crate::config::read_config_with_default_extensions;

        let omit_flag_json = r#"
    {
        "extensions": [".mts"]
    }
    "#;
        let temp_file = create_temp_file(omit_flag_json);
        let path = temp_file.path().to_str().unwrap();
        let config =
            read_config_with_default_extensions(path.to_string(), false, Some(false)).unwrap();
        assert!(!config.include_default_extensions);
        assert_eq!(config.extensions, vec![".mts".to_string()]);

        let disabled_json = r#"
    {
        "include_default_extensions": false,
        "extensions": [".mts"]
    }
    "#;
        let temp_file = create_temp_file(disabled_json);
        let path = temp_file.path().to_str().unwrap();
        let config =
            read_config_with_default_extensions(path.to_string(), false, Some(true)).unwrap();
        assert!(config.include_default_extensions);
        assert_eq!(
            config.extensions,
            vec![".js", ".jsx", ".ts", ".tsx", ".mts"]
        );

        let missing_config = read_config_with_default_extensions(
            "nonexistent_file.json".to_string(),
            false,
            Some(false),
        )
        .unwrap();
        assert!(!missing_config.include_default_extensions);
        assert!(missing_config.extensions.is_empty());
    }

    #[test]
    fn test_read_config_with_malformed_json_returns_error() {
        let temp_file = create_temp_file("{ invalid json");
        let path = temp_file.path().to_str().unwrap();

        let err = read_config(path.to_string(), false).expect_err("Expected ConfigError");
        let message = err.to_string();

        assert!(
            message.contains(path),
            "Expected error message to include config path {:?}, got: {}",
            path,
            message
        );
        assert!(
            message.contains("Failed to parse config file"),
            "Expected parse failure context, got: {}",
            message
        );
    }

    #[test]
    fn test_read_config_with_wrong_field_type_returns_error() {
        let invalid_json = r#"
    {
        "exclude_directories": ["/generated"],
        "score_cap": "50"
    }
    "#;
        let temp_file = create_temp_file(invalid_json);
        let path = temp_file.path().to_str().unwrap();

        let err = read_config(path.to_string(), false).expect_err("Expected ConfigError");
        let message = err.to_string();

        assert!(
            message.contains(path),
            "Expected error message to include config path {:?}, got: {}",
            path,
            message
        );
        assert!(
            message.contains("invalid type"),
            "Expected serde type mismatch detail, got: {}",
            message
        );
    }

    #[test]
    fn test_read_config_with_empty_file_returns_error() {
        let temp_file = create_temp_file("");
        let path = temp_file.path().to_str().unwrap();

        let err = read_config(path.to_string(), false).expect_err("Expected ConfigError");
        let message = err.to_string();

        assert!(
            message.contains(path),
            "Expected error message to include config path {:?}, got: {}",
            path,
            message
        );
        assert!(
            message.contains("Failed to parse config file"),
            "Expected parse failure context, got: {}",
            message
        );
    }

    #[test]
    fn test_read_config_with_non_utf8_file_returns_error() {
        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(&[0xff, 0xfe, 0xfd]).unwrap();
        let path = temp_file.path().to_str().unwrap();

        let err = read_config(path.to_string(), false).expect_err("Expected ConfigError");
        let message = err.to_string();

        assert!(
            message.contains(path),
            "Expected error message to include config path {:?}, got: {}",
            path,
            message
        );
        assert!(
            message.contains("Failed to read config file"),
            "Expected read failure context, got: {}",
            message
        );
    }
}
