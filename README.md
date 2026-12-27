# Moonlight

Moonlight is a Rust and React behavior comparer plus project-check evaluator for validating new implementations against known-good baselines. It is independently usable from the CLI and does not require an orchestrator.

## Landscape role

Moonlight is an evaluator, not an orchestrator or evidence collector:

- **agent-contracts** defines neutral cross-repository evaluation-result and evidence-reference contracts when Moonlight exchanges results with another ecosystem component. Moonlight-native run records remain Moonlight interfaces.
- **coding-tooling** discovers and runs deterministic project checks. Moonlight may evaluate their baseline/candidate outcomes but does not own repository capability discovery.
- **runtime-profiler** produces immutable runtime evidence. Direct profiler-bundle comparison is intentionally an edge adapter; producer-specific payloads do not become the shared interchange contract.
- **coding-agent-conventions** owns policy about when evaluation is required, acceptable thresholds, and how agents should react to evidence.
- **coding-agent-skills** owns reusable reasoning procedures and flows that may request evaluation through stable interfaces; it does not embed Moonlight semantics.
- **The caller** (a developer, coding agent or CI job) owns scheduling, the candidate identity, durable run state, and the decision to request/store a Moonlight evaluation; those responsibilities do not move into Moonlight.

The core flow is deliberately independent:

```text
candidate + baseline + optional evidence
                  |
                  v
              Moonlight
                  |
                  +--> Moonlight-native comparison records
                  |
                  +--> optional agent.evaluation-result/v1
                               |
                               +--> orchestrator or another consumer
```

A developer, coding agent, CI job, or lightweight loop may invoke Moonlight directly. An orchestrator is one possible consumer of the neutral result, not a prerequisite for producing an evaluation.

Moonlight must keep producer-specific adapters at its edge. Adding support for a runtime-profiler bundle must not make runtime-profiler's internal schema the shared interchange contract.

## Rust toolchain

`rust-toolchain.toml` is the canonical development, CI, release, and benchmark toolchain and tracks the Rust **stable** channel. The workspace `rust-version = "1.87"` remains the MSRV compatibility floor; it is not the repository's development toolchain.

## Command execution

Direct argv execution is the canonical command form for deterministic CLI targets. It avoids shell startup and parsing, is easier to reason about, and is the path Moonlight dogfoods by default.

The legacy shell-string forms (`--primary`, `--candidate`, `--secondary`, batch `primary`/`candidate`/`secondary`, and eval `command`) remain accepted for backward compatibility but are deprecated. Use them only when a target genuinely requires shell semantics such as pipelines, redirects, expansion, or `&&` composition. Moonlight emits a deprecation warning when those shell forms are used.

## Install

Install the Rust CLI:

```sh
cargo install moonlight-cli --locked
moonlight run \
  --primary-argv '["printf","%s\n","{\"value\":42}"]' \
  --candidate-argv '["printf","%s\n","{\"value\":43}"]'
```

Or download a prebuilt binary for Linux, macOS, or Windows from
[GitHub Releases](https://github.com/moritzbrantner/moonlight/releases).
Moonlight is no longer published to npm.

Evaluate a coding-agent patch against an existing project:

```sh
git diff --binary main > agent.patch
moonlight eval run --project moonlight.eval.toml --candidate-patch agent.patch --format markdown
```

Inside `moonlight.eval.toml`, prefer `argv = ["program", "arg", ...]` for checks. Retain `command = "..."` only for checks that actually need shell syntax.

### Neutral evaluation results

Use the same project checks for a Git ref or patch. Capture stdout from a live run to retain immutable identities.

```sh
moonlight eval run --project moonlight.eval.toml --candidate-ref feature --format evaluation-result
moonlight eval run --project moonlight.eval.toml --candidate-patch agent.patch --format evaluation-result --evidence reference.json --evidence candidate.json
```

The output is one `agent.evaluation-result/v1` JSON object. The baseline and ref candidate identify the detached commits checked out before evaluation. Patch candidates use `git-tree:<object-id>` for the applied tree, independent of the patch filename. Checks see the patch unstaged. The configuration digest covers effective concurrency, timeout, capture limit and ordered check definitions, including environment and normalization rules. Storage locations, patch paths and worktree retention are excluded.

Each optional `--evidence` file supplies one `agent.evidence/v1` reference. Moonlight checks the reference structure before starting checks and preserves input order and optional correlation context such as run IDs, candidate identities and scenarios. The caller verifies the referenced content and its relationship to the checks. Moonlight does not fetch URIs. Malformed references or setup failures exit with code 2 before a verdict is available.

A match or a fixed baseline failure counts as passed. Reference noise alone is inconclusive, and so is a check that exits with a failure on both sides, for example because its tool is missing or the baseline is already broken. A remaining suspicious difference fails the evaluation, and a target error takes precedence over all other classifications. Read `outcome` for the verdict. The process retains the native project evaluation exit codes. Stored comparison runs and `eval report` keep their existing formats because historical labels cannot establish immutable identities.

## Agent Workflow

For coding-agent goals, create an Agent Goal issue and follow
[`AGENTS.md`](AGENTS.md). CI is the full gate for a handoff.

Moonlight can also evaluate an agent branch or patch against the baseline:

```sh
bun run agent:eval -- --candidate-ref <branch-or-sha>
```

The GitHub Pages site explains the repository layout and shows the latest HTTP and CLI benchmark reports:

<https://moritzbrantner.github.io/moonlight/?page=overview>

For detailed local usage, see [docs/moonlight/README.md](docs/moonlight/README.md).

A local self-dogfood regression harness compares the published CLI against the current source build; see [tests/selfdogfood/README.md](tests/selfdogfood/README.md).
