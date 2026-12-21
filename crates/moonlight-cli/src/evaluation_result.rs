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
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub context: Option<EvidenceContext>,
}

/// Correlation labels carried intact across the evaluator boundary.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(transparent)]
pub struct EvidenceContext(
    #[serde(deserialize_with = "correlation_fields")] BTreeMap<String, serde_json::Value>,
);

fn correlation_fields<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<BTreeMap<String, serde_json::Value>, D::Error> {
    use serde::de::Error;
    use serde_json::Value;
    let fields = BTreeMap::<String, Value>::deserialize(input)?;
    if fields.is_empty() || (fields.contains_key("attemptId") && !fields.contains_key("runId")) {
        return Err(D::Error::custom(
            "empty evidence context or attempt without runId",
        ));
    }
    let nonempty = |value: &Value| value.as_str().is_some_and(|text| !text.is_empty());
    for (name, value) in &fields {
        let valid = match name.as_str() {
            "runId" | "attemptId" | "repository" | "capability" | "scenario" => nonempty(value),
            "sourceGitSha" => value.as_str().is_some_and(|sha| {
                (40..=64).contains(&sha.len()) && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
            }),
            "candidate" => value.as_object().is_some_and(|candidate| {
                candidate.len() == 2
                    && matches!(
                        candidate.get("kind").and_then(Value::as_str),
                        Some("git-commit" | "patch")
                    )
                    && candidate.get("identity").is_some_and(nonempty)
            }),
            _ => false,
        };
        if !valid {
            return Err(D::Error::custom(format!(
                "invalid evidence context field {name}"
            )));
        }
    }
    Ok(fields)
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
