# Analysis Quality Fixtures

`calibrated_feedback_pairs.json` contains eight before/after pairs for cause
clarification, consistent commitments, a stated dependency, a support cycle,
several simultaneous findings, and three severity pairs covering effective,
incomplete, vague, and irrelevant safeguards and a consequential contradiction.
Each pair has semantic review criteria. Set `OUSIA_CALIBRATION_FILTER=severity_`
to run only the severity cases.

The calibration gate runs each revision independently through assessment,
argument extraction, and diagnostics. It uses the production prompts, schemas,
validation, and bounded repairs. Reports include raw output, validated findings,
latency, and repair flags. A passing gate confirms structure, not semantic
quality; compare the outputs against each pair's review criteria.

Run from `src-tauri/`. Close the desktop app first and supply its signed-in
application data directory, model ID and reasoning depth. This explicitly
permits the gate to use Ousia's account for these synthetic fixtures. It does
not start a login flow or access saved ideas. Do not use the Codex CLI home.

```sh
RUST_MIN_STACK=33554432 \
OUSIA_CALIBRATION_REPORT=/tmp/ousia-calibration-openai.md \
OUSIA_CALIBRATION_APP_DATA="$HOME/Library/Application Support/com.ousialabs.ousia" \
OUSIA_CALIBRATION_MODEL='model-id' \
OUSIA_CALIBRATION_REASONING_EFFORT='supported-effort' \
cargo test --lib inference::tests::quality::real_calibrated_feedback_gate -- --ignored --exact --nocapture
```

The gate stops on the first pipeline failure and writes it to the report.
Inspect truncation errors and repair frequency alongside prose specificity and
false positives, particularly for the multi-finding pair. Each revision has a
15-minute ceiling, and the runtime is shut down when the gate finishes or fails.
