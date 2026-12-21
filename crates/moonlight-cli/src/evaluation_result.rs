//! Shared wire records for agent.evaluation-result/v1 and agent.evidence/v1.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceReference {
    pub schema_version: u32,
    pub kind: String,
    pub uri: String,
    pub digest: String,
    pub created_at: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub media_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub size_bytes: Option<serde_json::Number>,
}

// Optional reference fields can be absent, but the schema disallows explicit null.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(input).map(Some)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationResult {
    pub schema_version: u32,
    pub evaluation_id: String,
    pub evaluator: EvaluatorIdentity,
    pub baseline: EvaluationIdentity,
    pub candidate: EvaluationIdentity,
    pub outcome: String,
    pub summary: String,
    pub metrics: BTreeMap<String, serde_json::Value>,
    pub started_at: String,
    pub finished_at: String,
    pub evidence: Vec<EvidenceReference>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluatorIdentity {
    pub component: String,
    pub version: String,
    pub protocol: String,
    pub configuration_digest: String,
}

#[derive(Debug, Serialize)]
pub struct EvaluationIdentity {
    pub kind: String,
    pub identity: String,
}

/// Resolve a set of comparisons after project-specific fixes have been excluded.
/// A target error prevents a reliable verdict even alongside a known difference.
pub fn comparison_outcome<'a>(
    classifications: impl IntoIterator<Item = &'a moonlight_core::Classification>,
) -> &'static str {
    use moonlight_core::Classification::*;
    let mut outcome = None;
    for classification in classifications {
        match classification {
            TargetError => return "error",
            SuspiciousDifference | SuspiciousWithNoise => outcome = Some("failed"),
            ReferenceNoise if outcome != Some("failed") => outcome = Some("inconclusive"),
            Match if outcome.is_none() => outcome = Some("passed"),
            Match | ReferenceNoise => {}
        }
    }
    outcome.unwrap_or("inconclusive")
}
