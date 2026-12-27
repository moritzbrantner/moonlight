use super::summary::EvalSummary;
use crate::{
    eval_config::ProjectEvalConfig,
    evaluation_result::{
        EvaluationIdentity, EvaluationResult, EvaluatorIdentity, EvidenceReference,
    },
    worktree::{git, CandidateSource, EvalWorktrees},
};
use jiff::Timestamp;
use moonlight_core::Classification;
use sha2::{Digest, Sha256};

pub(super) struct Evaluation {
    baseline: EvaluationIdentity,
    candidate: EvaluationIdentity,
    evaluator: EvaluatorIdentity,
    started_at: String,
}

impl Evaluation {
    pub(super) fn capture(
        config: &ProjectEvalConfig,
        paths: &EvalWorktrees,
        source: &CandidateSource,
    ) -> anyhow::Result<Self> {
        let baseline = EvaluationIdentity {
            kind: "git-commit".into(),
            identity: git(&paths.primary, ["rev-parse", "HEAD"])?
                .trim()
                .to_owned(),
        };
        let candidate = match source {
            CandidateSource::Ref(_) => EvaluationIdentity {
                kind: "git-commit".into(),
                identity: git(&paths.candidate, ["rev-parse", "HEAD"])?
                    .trim()
                    .to_owned(),
            },
            CandidateSource::Patch(_) => {
                // Capture the applied tree, including new files, before checks can modify it.
                let tree = git(&paths.candidate, ["write-tree"])?;
                git(&paths.candidate, ["reset", "--mixed", "HEAD"])?;
                EvaluationIdentity {
                    kind: "patch".into(),
                    identity: format!("git-tree:{}", tree.trim()),
                }
            }
        };
        let policy = serde_json::to_vec(&(
            config.eval.jobs,
            config.eval.target_timeout_ms,
            config.eval.max_body_capture_bytes,
            &config.checks,
        ))?;
        Ok(Self {
            baseline,
            candidate,
            evaluator: EvaluatorIdentity {
                component: "moonlight".into(),
                version: env!("CARGO_PKG_VERSION").into(),
                protocol: "agent.evaluation-result/v1".into(),
                configuration_digest: format!("sha256:{}", hex::encode(Sha256::digest(policy))),
            },
            started_at: Timestamp::now().to_string(),
        })
    }

    pub(super) fn finish(
        self,
        summary: &EvalSummary,
        evidence: Vec<EvidenceReference>,
    ) -> EvaluationResult {
        let outcome = outcome(summary);
        EvaluationResult {
            schema_version: 1,
            evaluation_id: summary.eval_id.to_string(),
            evaluator: self.evaluator,
            baseline: self.baseline,
            candidate: self.candidate,
            outcome: outcome.to_owned(),
            summary: format!(
                "{} project checks, {} failed, {} fixed, {} unverified",
                summary.total_checks,
                summary.failed_checks.len(),
                summary.fixed_checks.len(),
                summary.unverified_checks.len()
            ),
            metrics: summary
                .classifications
                .iter()
                .map(|(key, count)| (key.clone(), (*count).into()))
                .collect(),
            started_at: self.started_at,
            finished_at: Timestamp::now().to_string(),
            evidence,
        }
    }
}

fn outcome(summary: &EvalSummary) -> &'static str {
    // A check fixed by the candidate contributes a success, even though its
    // raw observation differs. Preserve target errors regardless of status.
    let fixed: std::collections::HashSet<_> = summary
        .fixed_checks
        .iter()
        .map(|check| check.run_id)
        .collect();
    // The same failure on both sides is no evidence for the candidate.
    let unverified: std::collections::HashSet<_> = summary
        .unverified_checks
        .iter()
        .map(|check| check.run_id)
        .collect();
    crate::evaluation_result::comparison_outcome(summary.runs.iter().map(|run| {
        if !matches!(run.classification, Classification::TargetError) && fixed.contains(&run.run_id)
        {
            &Classification::Match
        } else if unverified.contains(&run.run_id) {
            &Classification::ReferenceNoise
        } else {
            &run.classification
        }
    }))
}

pub(super) fn load_references(
    paths: &[std::path::PathBuf],
) -> anyhow::Result<Vec<EvidenceReference>> {
    use anyhow::{ensure, Context};
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let digest = regex::Regex::new(r"^[a-z0-9][a-z0-9+._-]*:[A-Za-z0-9._~+/=-]+$")?;
    let timestamp = regex::Regex::new(
        r"^[0-9]{4}-[0-9]{2}-[0-9]{2}[Tt][0-9]{2}:[0-9]{2}:[0-9]{2}(?:[.][0-9]+)?(?:[Zz]|[+-][0-9]{2}:[0-9]{2})$",
    )?;
    paths
        .iter()
        .map(|path| {
            let data = std::fs::read(path)
                .with_context(|| format!("reading evidence {}", path.display()))?;
            let reference: EvidenceReference = serde_json::from_slice(&data)
                .with_context(|| format!("invalid evidence {}", path.display()))?;
            ensure!(
                reference.schema_version == 1
                    && !reference.kind.is_empty()
                    && !reference.uri.is_empty()
                    && digest.is_match(&reference.digest)
                    && timestamp.is_match(&reference.created_at)
                    && reference.created_at.parse::<Timestamp>().is_ok()
                    && reference
                        .media_type
                        .as_ref()
                        .is_none_or(|value| !value.is_empty())
                    && reference
                        .size_bytes
                        .as_ref()
                        .is_none_or(serde_json::Number::is_u64),
                "invalid agent.evidence/v1 reference {}",
                path.display()
            );
            Ok(reference)
        })
        .collect()
}
