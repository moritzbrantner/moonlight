use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use anyhow::{ensure, Context, Result};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;

use super::{digest, Run};
use crate::{evidence_reference, EvidenceReference};

#[derive(Deserialize)]
struct Manifest {
    schema_version: String,
    scenario_id: String,
    scenario_digest: String,
    environment_fingerprint_schema_version: Option<String>,
    environment_fingerprint: String,
    source: Source,
    files: Vec<Artifact>,
}

#[derive(Deserialize, PartialEq, Eq)]
pub(super) struct Source {
    git_sha: Option<String>,
    dirty: Option<bool>,
}

#[derive(Deserialize)]
struct Artifact {
    path: String,
    sha256: String,
}

#[derive(Deserialize, PartialEq, Eq)]
pub(super) struct RuntimeIdentity {
    pub(super) run: Value,
    pub(super) collectors: Value,
    pub(super) target: Value,
}

#[derive(Deserialize)]
pub(super) struct Metric {
    pub(super) id: String,
    pub(super) unit: String,
    pub(super) preferred_direction: Direction,
    pub(super) statistics: Statistics,
}

#[derive(Deserialize, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Direction {
    Lower,
    Higher,
}

#[derive(Deserialize)]
pub(super) struct Statistics {
    pub(super) sample_count: usize,
    pub(super) minimum: f64,
    pub(super) maximum: f64,
    pub(super) median: f64,
}

#[derive(Deserialize)]
struct Metrics {
    metrics: Vec<Metric>,
    samples: Vec<Sample>,
}

#[derive(Deserialize)]
struct Sample {
    succeeded: bool,
}

#[derive(Deserialize)]
pub(super) struct Hotspots {
    pub(super) status: String,
    pub(super) collector: Option<String>,
    pub(super) tool_version: Option<String>,
    pub(super) event: Option<String>,
    pub(super) metric: Option<String>,
    pub(super) unit: Option<String>,
    pub(super) sample_period: Option<u64>,
    pub(super) symbolization_mode: Option<String>,
    pub(super) target_toolchain_kind: Option<String>,
    pub(super) target_toolchain_fingerprint_schema_version: Option<String>,
    pub(super) target_toolchain_fingerprint: Option<String>,
    pub(super) total_weight: u64,
    pub(super) hotspots: Vec<Hotspot>,
}

#[derive(Deserialize)]
pub(super) struct Hotspot {
    pub(super) id: String,
    pub(super) symbol: String,
    pub(super) metric: String,
    pub(super) unit: String,
    pub(super) weight: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WorkInput {
    path: std::path::PathBuf,
    evidence: EvidenceReference,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkDocument {
    runtime_digest: String,
    metrics: BTreeMap<String, WorkMetric>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkMetric {
    unit: String,
    preferred_direction: Direction,
    samples: Vec<u64>,
}

pub(super) struct Bundle {
    pub(super) reference: EvidenceReference,
    manifest: Manifest,
    work_metrics: BTreeSet<String>,
    pub(super) work_reference: Option<EvidenceReference>,
    pub(super) runtime: RuntimeIdentity,
    pub(super) metrics: BTreeMap<String, Metric>,
    pub(super) successful: Option<bool>,
    pub(super) hotspots: Hotspots,
}

impl Bundle {
    pub(super) async fn load(profiler: &Path, base: &Path, run: &Run) -> Result<Self> {
        let path = base.join(&run.bundle);
        let reference = evidence_reference(profiler, &path, &run.uri, "runtime").await?;
        let bytes = fs::read(path.join("manifest.json"))?;
        ensure!(
            reference.uri == run.uri && reference.digest == digest(&bytes),
            "runtime manifest does not match evidence reference for {}",
            run.uri
        );
        let manifest: Manifest = serde_json::from_slice(&bytes)?;
        ensure!(
            manifest.schema_version == "runtime-profiler/bundle-manifest/v1",
            "unsupported runtime manifest schema"
        );

        let runtime = read_artifact(&path, &manifest, "scenario.json")?;
        let hotspots = read_artifact(&path, &manifest, "hotspots.json")?;
        let document: Metrics = read_artifact(&path, &manifest, "metrics.json")?;
        let successful = (!document.samples.is_empty())
            .then(|| document.samples.iter().all(|sample| sample.succeeded));
        let mut metrics = BTreeMap::new();
        for metric in document.metrics {
            let stats = &metric.statistics;
            ensure!(
                !metric.id.is_empty()
                    && !metric.unit.is_empty()
                    && stats.sample_count > 0
                    && stats.minimum <= stats.median
                    && stats.median <= stats.maximum,
                "invalid statistics or semantics for metric {}",
                metric.id
            );
            ensure!(
                metrics.insert(metric.id.clone(), metric).is_none(),
                "duplicate runtime metric"
            );
        }
        let mut work_metrics = BTreeSet::new();
        let mut work_reference = None;
        if let Some(input) = &run.work {
            let artifact = base.join(&input.path);
            ensure!(
                artifact.metadata()?.len() <= 1_048_576,
                "work evidence exceeds 1 MiB"
            );
            let bytes = fs::read(&artifact)?;
            let evidence = &input.evidence;
            ensure!(
                evidence.schema_version == 1
                    && evidence.kind == "deterministic-work"
                    && !evidence.uri.trim().is_empty()
                    && evidence.uri.len() <= 2048
                    && evidence.created_at.parse::<jiff::Timestamp>().is_ok()
                    && evidence
                        .media_type
                        .as_ref()
                        .is_none_or(|value| !value.is_empty())
                    && evidence
                        .size_bytes
                        .as_ref()
                        .is_none_or(|value| value.as_u64() == Some(bytes.len() as u64))
                    && evidence.digest == digest(&bytes),
                "invalid deterministic work evidence reference"
            );
            let document: WorkDocument = serde_json::from_slice(&bytes)?;
            ensure!(
                document.runtime_digest == reference.digest,
                "work evidence references a different runtime bundle"
            );
            ensure!(
                (1..=16).contains(&document.metrics.len()),
                "declare 1 to 16 work metrics"
            );
            for (id, metric) in document.metrics {
                ensure!(
                    !id.is_empty() && !metric.unit.is_empty() && !metrics.contains_key(&id),
                    "invalid or overlapping deterministic metric: {id}"
                );
                let mut samples = metric.samples;
                ensure!(
                    (1..=4096).contains(&samples.len())
                        && samples.iter().all(|sample| *sample <= (1 << 53)),
                    "deterministic metrics require 1 to 4096 exactly representable work counts"
                );
                samples.sort_unstable();
                let maximum = samples[samples.len() - 1] as f64;
                let minimum = samples[0] as f64;
                let middle = samples.len() / 2;
                let median = if samples.len() % 2 == 0 {
                    (samples[middle - 1] as f64).midpoint(samples[middle] as f64)
                } else {
                    samples[middle] as f64
                };
                work_metrics.insert(id.clone());
                metrics.insert(
                    id.clone(),
                    Metric {
                        id,
                        unit: metric.unit,
                        preferred_direction: metric.preferred_direction,
                        statistics: Statistics {
                            sample_count: samples.len(),
                            minimum,
                            maximum,
                            median,
                        },
                    },
                );
            }
            work_reference = Some(evidence.clone());
        }
        Ok(Self {
            reference,
            manifest,
            work_metrics,
            work_reference,
            runtime,
            successful,
            metrics,
            hotspots,
        })
    }

    pub(super) fn compare_identity(&self, other: &Self, same_point: bool) -> Result<()> {
        ensure!(
            self.manifest.scenario_id == other.manifest.scenario_id
                && (!same_point || self.manifest.scenario_digest == other.manifest.scenario_digest),
            "incomparable scenario identity"
        );
        ensure!(
            self.manifest
                .environment_fingerprint_schema_version
                .is_some()
                && self.manifest.environment_fingerprint_schema_version
                    == other.manifest.environment_fingerprint_schema_version
                && self.manifest.environment_fingerprint == other.manifest.environment_fingerprint,
            "incomparable or unsupported environment fingerprint"
        );
        ensure!(
            self.runtime.run == other.runtime.run
                && self.runtime.collectors == other.runtime.collectors,
            "incomparable runtime measurement plan"
        );
        let target_identity = |runtime: &RuntimeIdentity| {
            let mut target = runtime.target.clone();
            if !same_point {
                if let Some(fields) = target.as_object_mut() {
                    // Workload parameters may change across explicitly declared points.
                    // Executable, target type, and other stable fields still have to match.
                    fields.remove("request_count");
                    fields.remove("concurrency");
                    fields.remove("reproduction_sha256");
                }
            }
            target
        };
        ensure!(
            target_identity(&self.runtime) == target_identity(&other.runtime),
            "incomparable runtime target"
        );
        Ok(())
    }

    pub(super) fn is_work_metric(&self, id: &str) -> bool {
        self.work_metrics.contains(id)
    }

    pub(super) fn source(&self) -> &Source {
        &self.manifest.source
    }

    pub(super) fn scenario_digest(&self) -> &str {
        &self.manifest.scenario_digest
    }
}

fn read_artifact<T: DeserializeOwned>(path: &Path, manifest: &Manifest, name: &str) -> Result<T> {
    let entry = manifest
        .files
        .iter()
        .find(|file| file.path == name)
        .with_context(|| format!("runtime manifest omitted {name}"))?;
    let bytes = fs::read(path.join(name))?;
    ensure!(
        digest(&bytes) == format!("sha256:{}", entry.sha256),
        "runtime artifact changed after validation: {name}"
    );
    serde_json::from_slice(&bytes).with_context(|| format!("invalid {name}"))
}
