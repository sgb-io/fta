# Changelog

## v3.3.0

- Added the `--extensions`, `--exclude-filenames` and `--exclude-directories` CLI options. Each can be repeated, and overrides the matching list in `fta.json` ([#367](https://github.com/sgb-io/fta/pull/367))
- Added the `--suppress-warnings` CLI option. By default, language warnings are now only shown for files that appear in the output ([#366](https://github.com/sgb-io/fta/pull/366))
- Fix: adding a branch no longer improves a file's FTA score, and line count now affects the score of files with a cyclomatic complexity below 3 ([#368](https://github.com/sgb-io/fta/pull/368))
- Fix: line count no longer underflows for files with more comments than lines ([#368](https://github.com/sgb-io/fta/pull/368))
- Upgraded various internal Rust dependencies ([#363](https://github.com/sgb-io/fta/pull/363))

**[Potentially Breaking Changes]**

Some scores may change in v3.3.0 due to the scoring improvements made in PR [#368](https://github.com/sgb-io/fta/pull/368)

## v3.2.0

- The table footer now shows how many files are displayed out of the total analyzed, e.g. `Showing 15 of 17 files analyzed`, when some are hidden by `--exclude-under` or `--output-limit` ([#348](https://github.com/sgb-io/fta/pull/348))
- Upgraded the underlying swc libraries. A small number of files may see very slight score changes, for example those that use TypeScript `this` parameters ([#361](https://github.com/sgb-io/fta/pull/361))
- Upgraded various other internal Rust dependencies

## v3.1.0

- Fix: launcher should preserve paths and arguments containing spaces ([#339](https://github.com/sgb-io/fta/pull/339))
- Upgraded various internal Rust dependencies

## v3.0.1

- Upgraded various internal Rust dependencies

## v3.0.0

Breaking changes

- Upgraded the underlying swc libraries that fta depends on. This results in different scores, since various changes were made to improve the accuracy of how operands and operators are counted. It is also expected that this adds support for many cases of modern JavaScript/TypeScript syntax. For example, the `import with` syntax is now supported.

## v2.0.2

- Enabled support for TypeScript decorators

## v2.0.1

- Added type definition to NPM package
- Upgraded release actions to use up-to-date dependencies

## v2.0.0

Breaking changes

- The halstead calculation was corrected which results in different halstead + FTA scores

## v1.0.0

Breaking changes

- Added the `include_comments` option with a default value of `false`, which means that comments are no longer included in scoring by default
- Added the `exclude_under` option with a default value of `6`, which means that files that are under _n_ lines of code are excluded from output. This option also takes into account the `include_comments` option.
- Changed `output_limit` to (a) only affect the `table` format output and (b) work as expected.

Other changes

- Exposed `output_limit`, `score_cap`, `include_comments` and `exclude_under` as CLI options
- Fixed an `ENOBUFS` crash that could occur when analyzing very large projects

## v0.2.0

- Potentially breaking: changed linux target platforms: we now target `musl` linux on `x86_64`, `arm` and `aarch64`
  - This change should result in a more portable and widely compatible `fta-cli` on Linux systems
- Refactored Github Actions workflow so that the publishing of the npm packages is automatic and coupled with releasing the Rust crate

## v0.1.11

- Improved language detection, add retry mechanism ([#31](https://github.com/sgb-io/fta/pull/31))

## v0.1.10

- Fix binaries for Ubuntu

## v0.1.9

- Set +x permissions on macOS + linux binaries during build

## v0.1.8

- Added WASM npm module
- Refactored internals

## v0.1.7

- Internal fixes for the NPM module

## v0.1.4

- Added `--json` option

## v0.1.3

- Added npm package

## v0.1.2

- Initial release
