# Fast TypeScript Analyzer

FTA (Fast TypeScript Analyzer) is a super-fast TypeScript static analysis tool written in Rust. It captures static information about TypeScript code and generates easy-to-understand analytics that tell you about complexity and maintainability issues that you may want to address.

FTA uses [swc](https://github.com/swc-project/swc) to parse your code then runs various analytical routines against it to understand how complex and maintainable it is likely to be. JavaScript code is also supported.

**FTA is fast**: on typical hardware, it can analyze up to **1600 files per second**.

The full docs can be viewed on the [ftaproject.dev website](https://ftaproject.dev/).

## Quickstart

There are several ways to use `fta`. The simplest is to use `fta-cli`:

```
npx fta-cli path/to/project
```

Example output against the Redux project's `src` directory:

![Example FTA output listing Redux source files with their line count, FTA score and assessment. createStore.ts scores highest at 61.11, assessed as Needs improvement.](https://raw.githubusercontent.com/sgb-io/fta/main/example-output.svg)

When `--exclude-under` or `--output-limit` hides results, the table footer reports how many files are shown out of the total successfully analyzed.

Warnings are only emitted for displayed files (and files that fail to parse). Pass `--suppress-warnings` to silence all warnings.

For convenience, FTA generates a single `FTA Score` that serves as a general, overall indication of the quality of a particular TypeScript file.

That said, all metrics are exposed, and it is up to users to decide how it's metrics can enhance productivity for your team.

The full metrics available for each file:

```json
{
  "file_name": "combineReducers.ts",
  "cyclo": 28,
  "halstead": {
    "uniq_operators": 28,
    "uniq_operands": 55,
    "total_operators": 268,
    "total_operands": 199,
    "program_length": 467,
    "vocabulary_size": 83,
    "volume": 2977.1434144390137,
    "difficulty": 50.654545454545456,
    "effort": 150805.84641140167,
    "time": 8378.102578411204,
    "bugs": 0.9923811381463379
  },
  "line_count": 162,
  "fta_score": 56.72112393856469,
  "assessment": "Could be better"
}
```

For more information about scoring, what is happening under the hood and interpreting results, view the [Scoring docs](https://ftaproject.dev/docs/scoring).

## Call FTA from a script

1. To call FTA from a script, install `fta-cli` as a dependency and call it:

```bash
yarn add fta-cli
# or
npm install fta-cli
# or
pnpm install fta-cli
```

2. Call `fta` from a `package.json` script:

```json
"scripts": {
  "fta": "fta src"
}
```

## Call FTA from code

You can also call `fta-cli` from code:

```javascript
import { runFta } from "fta-cli";
// CommonJS alternative:
// const { runFta } = require("fta-cli");

// Print the standard ascii table output
const standardOutput = runFta("path/to/project");

// Alternatively, get the full output as JSON so that you can interact with it
const output = runFta("path/to/project", { json: true });
```

## Output

By default, `fta` outputs a table of output that summarizes the result. You can optionally supply the `json` argument to get the full output as JSON.

You can also get the JSON output in a scripting context:

```
fta /path/to/project --json
```

To generate a score badge on stdout (either SVG or a shields.io endpoint JSON payload):

```
fta /path/to/project --format badge
fta /path/to/project --format badge --badge-metric average --badge-format json
```

To save and embed a badge in Markdown:

```sh
fta /path/to/project --format badge > badge.svg
```

```markdown
![FTA score](badge.svg)
```

Supported options: `--badge-format <svg|json>` (default: `svg`) and `--badge-metric <worst|average|median>` (default: `worst`). Colors follow FTA's score assessment thresholds (green `<= 50`, yellow `> 50` and `<= 60`, red `> 60`, grey `-` when no files match), and scores are displayed with two decimal places to match the table output.

Badge metrics cover the same files as the JSON and CSV output, so files below `--exclude-under` (default: 6 lines) are not counted. Use `--exclude-under 0` to include every file. If `--score-cap` is exceeded, FTA exits with status 1 and produces no badge output, so redirecting with `> badge.svg` leaves an empty file.

For more information on using FTA, be sure to check out the [docs](https://ftaproject.dev).

## Configuring FTA

Various configuration options are available, including the ability to cause CI to fail if a certain score threshold is breached. See the full Configuration options on the [docs](https://ftaproject.dev/docs/configuration).

To replace the built-in default file extensions (`.js`, `.jsx`, `.ts`, `.tsx`), for example to exclude compiled `.js` files, set `"include_default_extensions": false` in `fta.json` (or pass `--include-default-extensions false`), and list the extensions you want in `"extensions"` or pass them with `--extensions`. Without that setting, your extensions are added to the defaults.

## Docs

Read the full documentation on the [docs](https://ftaproject.dev).

## License

[MIT](LICENSE.md)

