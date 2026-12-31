# Evaluating server runtime evidence

Run the workload and capture each comparable point outside Moonlight. The
[runtime-profiler documentation](https://github.com/moritzbrantner/runtime-profiler/blob/main/docs/moonlight.md)
describes the bundle boundary. The evaluator asks the producer's
`evidence-reference` command to validate the bundle and retains its neutral
reference. It binds the documents it reads to the manifest digest and emits
the existing `agent.evaluation-result/v1` contract.

```sh
moonlight-runtime-profile --runtime-profiler /path/to/runtime-profiler \
  --policy runtime-evaluation.json --format json
```

Use `--format text` for the same measurements, hypotheses and evidence links in
a human-readable report. Exit codes are 0 for passed, 2 for failed, 3 for
inconclusive, and 1 for invalid input or an execution error. The existing
`moonlight eval run` workflow still runs repository checks. The single-pair
`moonlight-runtime-profile --reference … --candidate …` score workflow requires
an explicit `--minimum-score` for a score-based verdict.
A candidate with failed runs fails. A reference with failed runs is inconclusive,
because its timings are no baseline.

## Policy and comparable evidence

The caller supplies the metric rules, run conditions and recorded bundle
locations. Bundle paths are relative to the policy file. Evidence URIs locate
the same immutable bundles and can point to published storage.

```json
{
  "minimum_samples": 3,
  "metrics": {
    "process.wall_time": { "kind": "advisory", "noise_floor": 5 },
    "process.max_observed_rss": { "kind": "advisory" }
  },
  "points": [
    {
      "reference": [
        {
          "bundle": "reference",
          "uri": "https://evidence.example/reference",
          "context": {
            "build": "release; x86_64-linux; default features; Rust 1.100.1",
            "hardware": "dedicated runner 17; fixed CPU affinity and runtime",
            "measurement": "workload v1; process collector; warmup=1; measured=3"
          }
        }
      ],
      "candidate": [
        {
          "bundle": "candidate",
          "uri": "https://evidence.example/candidate",
          "context": {
            "build": "release; x86_64-linux; default features; Rust 1.100.1",
            "hardware": "dedicated runner 17; fixed CPU affinity and runtime",
            "measurement": "workload v1; process collector; warmup=1; measured=3"
          }
        }
      ]
    }
  ]
}
```

Give each repetition its own capture bundle. The context fields supplement the
producer metadata. Record the target, build profile, features, toolchain,
runner, CPU and runtime, workload version, and capture settings relevant to the
measurement. The producer's scenario ID and digest must match within each
point. The environment fingerprint and version, run configuration, collectors,
target semantics and caller context must match. Recorded source provenance must
stay consistent within each side. The reference and candidate may use different
source revisions.

Each required metric must have matching units and preferred direction and
enough samples on both sides. The report gives sample counts, bundle counts,
pooled extrema, median of bundle medians and the median delta in the measured
unit. The median of bundle medians gives each repeat equal weight. Supply a
calibrated `noise_floor` from equivalent repeated runs, in the metric's units.
An advisory regression requires separation between the observed ranges beyond
that floor, which defaults to zero extra tolerance. Advisory-only evaluations
return inconclusive, including runs where every selected metric is comparable.
A live incident bundle may contain hotspot observations without a completed
controlled workload or comparable metrics. Reproduce the workload in regular
profiler captures for a controlled comparison.

## Scaling and hotspot hypotheses

Set `"sweep_dimension": "clients"` and give each point a `dimensions` object such
as `{"clients": 4, "zones": 1}`. All dimensions apart from the swept one must
stay fixed. Use the same producer scenario ID and a distinct scenario digest at
each scale. The caller is responsible for making the declared scale the only
workload change.

The report gives cost per unit and adjacent-point cost growth. Set
`maximum_growth_ratio` on a lower-is-better cost metric to flag a scaling
hypothesis when even the conservative observed-growth ratio
`candidate growth / reference growth` exceeds the caller's bound. Meeting it
depends on both runs having positive measurements and comparable units and
directions across the two points. The report recommends a midpoint or repeats
at the two points if no integer fits between them.

When paired hotspot collections have matching recorded semantics, the report
shows up to five increases in normalized weight share. It compares identifiers
recorded in every repetition, since truncated profiler output can omit
symbols. An increase is a bottleneck hypothesis to inspect alongside the
producer evidence. Resource and timing deltas, scaling hypotheses, and hotspot
shifts are advisory.

## Deterministic work contracts

For a blocking work rule, declare the metric as
`{"kind": "deterministic", "limit": 120}`. A lower-is-better counter fails if
any candidate sample exceeds the limit. A higher-is-better counter fails if
any candidate sample falls below it. A known candidate workload failure also
blocks. A required missing metric or incomparable evidence yields inconclusive
when there is no known failure.

Each run supplies its own normalized counter document through an optional
`work` object. Set `work.path` to a JSON file relative to the policy, and
`work.evidence` to its `agent.evidence/v1` reference. Use kind
`deterministic-work` and the SHA-256 digest of the counter document bytes.
The evaluator retains this reference alongside the profiler's. The counter
document identifies the producer manifest by its evidence digest and uses
nonnegative integer samples.

```json
{
  "runtime_digest": "sha256:<runtime manifest hash>",
  "metrics": {
    "work.operations": {
      "unit": "count",
      "preferred_direction": "lower",
      "samples": [100, 100, 100]
    }
  }
}
```

The same `minimum_samples` applies to work counters. Moonlight consumes these
observations and applies the supplied rules. Workload generation,
instrumentation, scheduling and threshold ownership stay with the caller.
