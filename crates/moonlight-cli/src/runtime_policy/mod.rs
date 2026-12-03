mod bundle;
mod hotspots;
mod metrics;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{emit, timestamp, EvaluationIdentity, EvaluationResult, EvaluatorIdentity, Format};

use self::bundle::Bundle;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    minimum_samples: usize,
    sweep_dimension: Option<String>,
    metrics: BTreeMap<String, metrics::Rule>,
    points: Vec<Point>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    #[serde(default)]
    dimensions: BTreeMap<String, u64>,
    reference: Vec<Run>,
    candidate: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    bundle: PathBuf,
    uri: String,
    context: CaptureContext,
    work: Option<bundle::WorkInput>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct CaptureContext {
    build: String,
    hardware: String,
    measurement: String,
}

struct LoadedRun<'a> {
    context: &'a CaptureContext,
    bundle: Bundle,
}

struct LoadedPoint<'a> {
    scale: u64,
    dimensions: &'a BTreeMap<String, u64>,
    reference: Vec<LoadedRun<'a>>,
    candidate: Vec<LoadedRun<'a>>,
}

impl<'a> LoadedPoint<'a> {
    fn runs(&self) -> impl Iterator<Item = &LoadedRun<'a>> {
        self.reference.iter().chain(&self.candidate)
    }
}

#[derive(Default)]
struct Report {
    metrics: BTreeMap<String, Value>,
    failed: bool,
    incomplete: bool,
    work_checked: bool,
}

impl Report {
    fn record(&mut self, key: impl Into<String>, value: impl Into<Value>) {
        self.metrics.insert(key.into(), value.into());
    }

    fn issue(&mut self, key: impl Into<String>, value: impl Into<Value>) {
        self.incomplete = true;
        self.record(key, value);
    }
}

pub(super) async fn run(profiler: &Path, path: &Path, format: Format) -> Result<ExitCode> {
    let started_at = timestamp();
    let bytes =
        fs::read(path).with_context(|| format!("read runtime policy {}", path.display()))?;
    let policy: Policy = serde_json::from_slice(&bytes).context("invalid runtime policy")?;
    policy.validate()?;
    let base = path.parent().context("missing policy directory")?;
    let dimension = policy.sweep_dimension.as_deref();
    let mut points = Vec::new();
    for point in &policy.points {
        points.push(LoadedPoint {
            scale: dimension.map_or(1, |name| point.dimensions[name]),
            dimensions: &point.dimensions,
            reference: load_runs(profiler, base, &point.reference).await?,
            candidate: load_runs(profiler, base, &point.candidate).await?,
        });
    }
    points.sort_by_key(|point| point.scale);

    let mut report = Report::default();
    if let Some(dimension) = dimension {
        report.record("sweep_dimension", dimension);
    }
    let mut observed = BTreeSet::new();
    let mut scenario_digests = BTreeSet::new();
    for point in &points {
        for (dimension, value) in point.dimensions {
            report.record(
                format!("point.{}.dimension.{dimension}", point.scale),
                *value,
            );
        }
        ensure!(
            scenario_digests.insert(point.reference[0].bundle.scenario_digest()),
            "distinct sweep points must have distinct producer scenario digests"
        );
        for (side, runs) in [
            ("reference", &point.reference),
            ("candidate", &point.candidate),
        ] {
            for (index, run) in runs.iter().enumerate() {
                let digest = &run.bundle.reference.digest;
                // Self-comparison is valid. Counting a bundle twice on one side is not.
                ensure!(
                    observed.insert((side, digest)),
                    "duplicate runtime evidence on one side"
                );
                let key = format!("point.{}.{side}.{}", point.scale, index + 1);
                report.record(format!("{key}.bundle_digest"), digest.as_str());
            }
        }
        let status_key = format!("point.{}.status", point.scale);
        if let Err(error) = comparable(&points[0], point) {
            report.issue(status_key, error.to_string());
            continue;
        }
        if point
            .reference
            .iter()
            .any(|run| run.bundle.successful == Some(false))
        {
            report.issue(
                status_key,
                "reference workload did not complete successfully",
            );
            continue;
        }
        if point
            .candidate
            .iter()
            .any(|run| run.bundle.successful == Some(false))
        {
            report.failed = true;
            report.record(
                status_key,
                "candidate workload did not complete successfully",
            );
            continue;
        }
        report.record(status_key, "comparable");
        if point.runs().any(|run| run.bundle.successful.is_none()) {
            report.issue(
                format!("point.{}.workload_status", point.scale),
                "measured workload completion is unavailable",
            );
        }
        hotspots::compare(point, &mut report);
    }

    for (id, rule) in &policy.metrics {
        metrics::compare(id, rule, &points, &policy, &mut report);
    }

    let (outcome, summary) = if report.failed {
        (
            "failed",
            "A deterministic work contract or candidate workload failed.",
        )
    } else if report.incomplete {
        (
            "inconclusive",
            "Required evidence is incomplete or incomparable. See point and metric diagnostics.",
        )
    } else if report.work_checked {
        (
            "passed",
            "Deterministic work contracts passed. Timing and scaling signals are advisory.",
        )
    } else {
        (
            "inconclusive",
            "Runtime comparisons are advisory. No deterministic work contract was evaluated.",
        )
    };
    let references = points.iter().flat_map(|point| &point.reference);
    let candidates = points.iter().flat_map(|point| &point.candidate);
    let baseline = identity(references.clone())?;
    let candidate = identity(candidates.clone())?;
    let evidence = references
        .chain(candidates)
        .flat_map(|run| std::iter::once(&run.bundle.reference).chain(&run.bundle.work_reference))
        .cloned()
        .collect();
    emit(
        &EvaluationResult {
            schema_version: 1,
            evaluation_id: Uuid::new_v4().to_string(),
            evaluator: EvaluatorIdentity {
                component: "moonlight".to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                protocol: "runtime-profiler-bundle/v1".to_owned(),
                configuration_digest: digest(&serde_json::to_vec(
                    &serde_json::from_slice::<Value>(&bytes)?,
                )?),
            },
            baseline,
            candidate,
            outcome: outcome.to_owned(),
            summary: summary.to_owned(),
            metrics: report.metrics,
            started_at,
            finished_at: timestamp(),
            evidence,
        },
        format,
    )
}

async fn load_runs<'a>(
    profiler: &Path,
    base: &Path,
    runs: &'a [Run],
) -> Result<Vec<LoadedRun<'a>>> {
    let mut loaded = Vec::with_capacity(runs.len());
    for run in runs {
        loaded.push(LoadedRun {
            context: &run.context,
            bundle: Bundle::load(profiler, base, run).await?,
        });
    }
    Ok(loaded)
}

fn comparable(first: &LoadedPoint<'_>, point: &LoadedPoint<'_>) -> Result<()> {
    let anchor = &first.reference[0];
    for (side, expected_source) in [
        (&point.reference, first.reference[0].bundle.source()),
        (&point.candidate, first.candidate[0].bundle.source()),
    ] {
        ensure!(
            side.iter()
                .all(|run| run.bundle.source() == expected_source),
            "incomparable source revisions within one side of the comparison"
        );
    }
    for run in point.runs() {
        ensure!(
            run.context == anchor.context,
            "incomparable build, hardware, or measurement context"
        );
        anchor.bundle.compare_identity(&run.bundle, false)?;
        point.reference[0]
            .bundle
            .compare_identity(&run.bundle, true)?;
    }
    Ok(())
}

fn identity<'a>(runs: impl Iterator<Item = &'a LoadedRun<'a>>) -> Result<EvaluationIdentity> {
    let digests: Vec<_> = runs.map(|run| &run.bundle.reference.digest).collect();
    let identity = if let [single] = digests.as_slice() {
        (*single).clone()
    } else {
        digest(&serde_json::to_vec(&digests)?)
    };
    Ok(EvaluationIdentity {
        kind: "evidence-bundle".to_owned(),
        identity,
    })
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

impl Policy {
    fn validate(&self) -> Result<()> {
        ensure!(self.minimum_samples > 0, "minimum_samples must be positive");
        ensure!(
            (1..=16).contains(&self.metrics.len()),
            "declare 1 to 16 metrics"
        );
        ensure!(
            (1..=16).contains(&self.points.len()),
            "declare 1 to 16 points"
        );
        for (id, rule) in &self.metrics {
            ensure!(
                !id.is_empty() && id.len() <= 100,
                "invalid metric identifier"
            );
            rule.validate(self.sweep_dimension.is_some())?;
        }
        let first = &self.points[0];
        let mut scales = BTreeSet::new();
        if self.sweep_dimension.is_some() {
            ensure!(
                self.points.len() >= 2,
                "a sweep requires at least two points"
            );
        } else {
            ensure!(
                self.points.len() == 1,
                "multiple points require a sweep dimension"
            );
        }
        for point in &self.points {
            ensure!(
                point.dimensions.len() <= 16
                    && point
                        .dimensions
                        .keys()
                        .all(|key| !key.is_empty() && key.len() <= 100),
                "declare at most 16 dimensions with nonempty names up to 100 bytes"
            );
            if let Some(dimension) = &self.sweep_dimension {
                let scale = *point
                    .dimensions
                    .get(dimension)
                    .context("missing sweep dimension")?;
                ensure!(
                    scale > 0 && scale <= u32::MAX.into() && scales.insert(scale),
                    "sweep scales must be unique positive 32-bit integers"
                );
                ensure!(
                    point
                        .dimensions
                        .iter()
                        .filter(|(key, _)| *key != dimension)
                        .eq(first.dimensions.iter().filter(|(key, _)| *key != dimension)),
                    "only the declared sweep dimension may vary"
                );
            }
            for side in [&point.reference, &point.candidate] {
                ensure!(
                    (1..=8).contains(&side.len()),
                    "declare 1 to 8 bundles per side at each point"
                );
                for run in side {
                    for field in [
                        &run.context.build,
                        &run.context.hardware,
                        &run.context.measurement,
                    ] {
                        ensure!(
                            !field.trim().is_empty(),
                            "capture context fingerprints must be nonempty"
                        );
                    }
                }
            }
        }
        Ok(())
    }
}
