use anyhow::{ensure, Context, Result};
use serde::Deserialize;

use super::{bundle::Direction, LoadedPoint, LoadedRun, Policy, Report};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Rule {
    Advisory {
        #[serde(default)]
        noise_floor: f64,
        maximum_growth_ratio: Option<f64>,
    },
    Deterministic {
        limit: f64,
        maximum_growth_ratio: Option<f64>,
    },
}

impl Rule {
    pub(super) fn validate(&self, sweep: bool) -> Result<()> {
        match self {
            Self::Advisory { noise_floor, .. } => ensure!(
                noise_floor.is_finite() && *noise_floor >= 0.0,
                "noise floor must be nonnegative and finite"
            ),
            Self::Deterministic { limit, .. } => {
                ensure!(limit.is_finite(), "work limit must be finite")
            }
        }
        if let Some(ratio) = self.growth_limit() {
            ensure!(
                sweep && ratio.is_finite() && ratio > 0.0,
                "maximum_growth_ratio requires a sweep and a finite positive ratio"
            );
        }
        Ok(())
    }

    fn growth_limit(&self) -> Option<f64> {
        match self {
            Self::Advisory {
                maximum_growth_ratio,
                ..
            }
            | Self::Deterministic {
                maximum_growth_ratio,
                ..
            } => *maximum_growth_ratio,
        }
    }
}

struct Distribution<'a> {
    unit: &'a str,
    direction: Direction,
    samples: usize,
    minimum: f64,
    maximum: f64,
    median: f64,
}

impl<'a> Distribution<'a> {
    fn read(id: &str, runs: &'a [LoadedRun<'_>], minimum_samples: usize) -> Result<Self> {
        let metrics = runs
            .iter()
            .map(|run| {
                run.bundle
                    .metrics
                    .get(id)
                    .with_context(|| format!("missing {id}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let first = metrics[0];
        let mut medians = Vec::new();
        let mut minimum = first.statistics.minimum;
        let mut maximum = first.statistics.maximum;
        let mut samples = 0usize;
        for metric in metrics {
            ensure!(
                metric.unit == first.unit
                    && metric.preferred_direction == first.preferred_direction,
                "incomparable metric unit or preferred direction"
            );
            medians.push(metric.statistics.median);
            minimum = minimum.min(metric.statistics.minimum);
            maximum = maximum.max(metric.statistics.maximum);
            samples = samples
                .checked_add(metric.statistics.sample_count)
                .context("sample count overflow")?;
        }
        ensure!(
            samples >= minimum_samples,
            "insufficient samples ({samples}; need {minimum_samples})"
        );
        medians.sort_by(f64::total_cmp);
        let middle = medians.len() / 2;
        let median = if medians.len() % 2 == 0 {
            medians[middle - 1].midpoint(medians[middle])
        } else {
            medians[middle]
        };
        Ok(Self {
            unit: &first.unit,
            direction: first.preferred_direction,
            samples,
            minimum,
            maximum,
            median,
        })
    }

    fn matches(&self, other: &Self) -> bool {
        self.unit == other.unit && self.direction == other.direction
    }

    fn record(&self, prefix: &str, repetitions: usize, scale: Option<u64>, report: &mut Report) {
        report.record(format!("{prefix}.samples"), self.samples);
        report.record(format!("{prefix}.repetitions"), repetitions);
        report.record(format!("{prefix}.minimum"), self.minimum);
        report.record(format!("{prefix}.maximum"), self.maximum);
        report.record(format!("{prefix}.median_of_bundle_medians"), self.median);
        if let Some(scale) = scale {
            report.record(
                format!("{prefix}.cost_per_unit"),
                self.median / scale as f64,
            );
        }
    }
}

pub(super) fn compare(
    id: &str,
    rule: &Rule,
    points: &[LoadedPoint<'_>],
    policy: &Policy,
    report: &mut Report,
) {
    let mut previous: Option<(u64, Distribution<'_>, Distribution<'_>)> = None;
    for point in points {
        let prefix = format!("point.{}.metric.{id}", point.scale);
        if report
            .metrics
            .get(&format!("point.{}.status", point.scale))
            .and_then(serde_json::Value::as_str)
            != Some("comparable")
        {
            previous = None;
            continue;
        }
        let distributions = (|| {
            let reference = Distribution::read(id, &point.reference, policy.minimum_samples)
                .context("reference")?;
            let candidate = Distribution::read(id, &point.candidate, policy.minimum_samples)
                .context("candidate")?;
            ensure!(
                reference.matches(&candidate),
                "incomparable metric unit or preferred direction"
            );
            Ok::<_, anyhow::Error>((reference, candidate))
        })();
        let (reference, candidate) = match distributions {
            Ok(value) => value,
            Err(error) => {
                report.issue(format!("{prefix}.status"), format!("{error:#}"));
                previous = None;
                continue;
            }
        };
        let scale = policy.sweep_dimension.as_ref().map(|_| point.scale);
        reference.record(
            &format!("{prefix}.reference"),
            point.reference.len(),
            scale,
            report,
        );
        candidate.record(
            &format!("{prefix}.candidate"),
            point.candidate.len(),
            scale,
            report,
        );
        report.record(format!("{prefix}.unit"), reference.unit);
        report.record(
            format!("{prefix}.delta"),
            candidate.median - reference.median,
        );
        match rule {
            Rule::Deterministic { limit, .. } => {
                // Timing shares the same producer envelope as deterministic
                // measurements. Require caller work-counter provenance before
                // permitting any blocking decision.
                if !point.runs().all(|run| run.bundle.is_work_metric(id)) {
                    report.issue(
                        format!("{prefix}.status"),
                        "deterministic policy requires caller work-counter evidence",
                    );
                    previous = None;
                    continue;
                }
                report.work_checked = true;
                let exceeded = match reference.direction {
                    Direction::Lower => candidate.maximum > *limit,
                    Direction::Higher => candidate.minimum < *limit,
                };
                report.failed |= exceeded;
                report.record(format!("{prefix}.limit"), *limit);
                report.record(
                    format!("{prefix}.status"),
                    if exceeded {
                        "work contract failed"
                    } else {
                        "work contract passed"
                    },
                );
            }
            Rule::Advisory { noise_floor, .. } => {
                let separation = match reference.direction {
                    Direction::Lower => candidate.minimum - reference.maximum,
                    Direction::Higher => reference.minimum - candidate.maximum,
                };
                report.record(format!("{prefix}.noise_floor"), *noise_floor);
                report.record(
                    format!("{prefix}.status"),
                    if separation > *noise_floor {
                        "advisory regression beyond observed ranges and configured noise floor"
                    } else {
                        "advisory evidence within noise floor or overlapping ranges"
                    },
                );
            }
        }
        if let Some((lower, lower_ref, lower_candidate)) = previous.take() {
            compare_growth(
                &prefix,
                (lower, point.scale),
                (&lower_ref, &reference),
                (&lower_candidate, &candidate),
                rule.growth_limit(),
                report,
            );
        }
        previous = Some((point.scale, reference, candidate));
    }
}

fn compare_growth(
    prefix: &str,
    scales: (u64, u64),
    reference: (&Distribution<'_>, &Distribution<'_>),
    candidate: (&Distribution<'_>, &Distribution<'_>),
    limit: Option<f64>,
    report: &mut Report,
) {
    let (lower, upper) = scales;
    let (lr, ur) = reference;
    let (lc, uc) = candidate;
    let key = format!("{prefix}.scaling_from_{lower}");
    if !lr.matches(ur) || !lc.matches(uc) || [lr, ur, lc, uc].iter().any(|d| d.minimum <= 0.0) {
        report.issue(
            format!("{key}.status"),
            "scaling ratios require comparable positive distributions",
        );
        return;
    }
    let scale_ratio = upper as f64 / lower as f64;
    let reference_growth = ur.median / lr.median;
    let candidate_growth = uc.median / lc.median;
    report.record(
        format!("{key}.reference_cost_growth"),
        reference_growth / scale_ratio,
    );
    report.record(
        format!("{key}.candidate_cost_growth"),
        candidate_growth / scale_ratio,
    );
    report.record(
        format!("{key}.candidate_vs_reference_growth"),
        candidate_growth / reference_growth,
    );
    let conservative_ratio = (uc.minimum / lc.maximum) / (ur.maximum / lr.minimum);
    report.record(
        format!("{key}.growth_ratio_lower_bound"),
        conservative_ratio,
    );
    if let Some(limit) = limit {
        if uc.direction != Direction::Lower {
            report.issue(
                format!("{key}.status"),
                "maximum_growth_ratio requires a lower-is-better cost metric",
            );
        } else if conservative_ratio > limit {
            report.record(format!("{key}.status"), "scaling anomaly hypothesis");
            let midpoint = lower + (upper - lower) / 2;
            if midpoint > lower {
                report.record(format!("{key}.recommended_next_scale"), midpoint);
            } else {
                report.record(
                    format!("{key}.recommendation"),
                    "repeat the two adjacent scales",
                );
            }
        } else {
            report.record(
                format!("{key}.status"),
                "growth within configured shape or observed noise",
            );
        }
    }
}
