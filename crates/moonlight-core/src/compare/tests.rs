use super::*;
use crate::{target::CapturedTarget, Classification, DiffKind, TargetObservation};
use bytes::Bytes;
use std::collections::BTreeMap;

fn config() -> CompareConfig {
    CompareConfig::new(
        &[
            "$.timestamp".into(),
            "$.requestId".into(),
            "$.traceId".into(),
            "$.id".into(),
        ],
        &[
            "date".into(),
            "server".into(),
            "set-cookie".into(),
            "x-request-id".into(),
            "traceparent".into(),
        ],
        false,
    )
}

fn target(status: u16, headers: &[(&str, &str)], body: &str) -> CapturedTarget {
    target_with_stderr(status, headers, body, "")
}

fn target_with_stderr(
    status: u16,
    headers: &[(&str, &str)],
    body: &str,
    stderr: &str,
) -> CapturedTarget {
    CapturedTarget {
        observation: TargetObservation {
            status: Some(status),
            headers: headers
                .iter()
                .map(|(key, value)| (key.to_ascii_lowercase(), value.to_string()))
                .collect(),
            body: capture_body(body.as_bytes(), 1024),
            stderr: Some(capture_body(stderr.as_bytes(), 1024)),
            latency_ms: 1,
            error: None,
        },
        transport_headers: Default::default(),
        body_bytes: Bytes::copy_from_slice(body.as_bytes()),
        stderr_bytes: Bytes::copy_from_slice(stderr.as_bytes()),
    }
}

fn target_error(message: &str) -> CapturedTarget {
    CapturedTarget {
        observation: TargetObservation {
            status: None,
            headers: BTreeMap::new(),
            body: capture_body(&[], 1024),
            stderr: None,
            latency_ms: 1,
            error: Some(message.to_string()),
        },
        transport_headers: Default::default(),
        body_bytes: Bytes::new(),
        stderr_bytes: Bytes::new(),
    }
}

#[test]
fn identical_targets_match() {
    let primary = target(
        200,
        &[("content-type", "application/json")],
        r#"{"ok":true}"#,
    );
    let candidate = target(
        200,
        &[("content-type", "application/json")],
        r#"{"ok":true}"#,
    );
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::Match);
    assert!(result.raw_candidate_diffs.is_empty());
}

#[test]
fn identical_non_json_bodies_match() {
    let primary = target(200, &[], "plain text");
    let candidate = target(200, &[], "plain text");
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::Match);
    assert!(result.raw_candidate_diffs.is_empty());
}

#[test]
fn candidate_difference_without_secondary_is_suspicious() {
    let primary = target(200, &[], r#"{"ok":true,"value":1}"#);
    let candidate = target(200, &[], r#"{"ok":true,"value":2}"#);
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert_eq!(result.noise_filtered_diffs[0].path, "$.value");
}

#[test]
fn candidate_matching_primary_on_noisy_path_is_reference_noise() {
    let primary = target(200, &[], r#"{"region":"a","value":1}"#);
    let candidate = target(200, &[], r#"{"region":"a","value":1}"#);
    let secondary = target(200, &[], r#"{"region":"b","value":1}"#);
    let result = compare_targets(&primary, &candidate, Some(&secondary), &config());
    assert_eq!(result.classification, Classification::ReferenceNoise);
    assert_eq!(result.reference_noise[0].path, "$.region");
}

#[test]
fn candidate_matching_secondary_on_noisy_path_is_reference_noise() {
    let primary = target(200, &[], r#"{"region":"a","value":1}"#);
    let candidate = target(200, &[], r#"{"region":"b","value":1}"#);
    let secondary = target(200, &[], r#"{"region":"b","value":1}"#);
    let result = compare_targets(&primary, &candidate, Some(&secondary), &config());
    assert_eq!(result.classification, Classification::ReferenceNoise);
    assert!(result.noise_filtered_diffs.is_empty());
}

#[test]
fn candidate_different_from_both_references_is_suspicious_with_noise() {
    let primary = target(200, &[], r#"{"region":"a","value":1}"#);
    let candidate = target(200, &[], r#"{"region":"c","value":1}"#);
    let secondary = target(200, &[], r#"{"region":"b","value":1}"#);
    let result = compare_targets(&primary, &candidate, Some(&secondary), &config());
    assert_eq!(result.classification, Classification::SuspiciousWithNoise);
    assert_eq!(result.noise_filtered_diffs[0].path, "$.region");
}

#[test]
fn status_noise_uses_candidate_must_match_reference_rule() {
    let primary = target(200, &[], r#"{"ok":true}"#);
    let candidate = target(500, &[], r#"{"ok":true}"#);
    let secondary = target(404, &[], r#"{"ok":true}"#);
    let result = compare_targets(&primary, &candidate, Some(&secondary), &config());
    assert_eq!(result.classification, Classification::SuspiciousWithNoise);
    assert_eq!(result.noise_filtered_diffs[0].kind, DiffKind::Status);
}

#[test]
fn header_noise_filters_when_candidate_matches_secondary() {
    let primary = target(200, &[("x-region", "a")], "ok");
    let candidate = target(200, &[("x-region", "b")], "ok");
    let secondary = target(200, &[("x-region", "b")], "ok");
    let result = compare_targets(&primary, &candidate, Some(&secondary), &config());
    assert_eq!(result.classification, Classification::ReferenceNoise);
}

#[test]
fn stderr_differences_are_compared_by_default() {
    let primary = target_with_stderr(0, &[], "ok", "primary");
    let candidate = target_with_stderr(0, &[], "ok", "candidate");
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert_eq!(result.noise_filtered_diffs[0].kind, DiffKind::Stderr);
}

#[test]
fn stderr_can_be_ignored() {
    let primary = target_with_stderr(0, &[], "ok", "primary");
    let candidate = target_with_stderr(0, &[], "ok", "candidate");
    let config = CompareConfig::new(&[], &[], true);
    let result = compare_targets(&primary, &candidate, None, &config);
    assert_eq!(result.classification, Classification::Match);
}

#[test]
fn target_errors_are_top_level_errors() {
    let primary = target(200, &[], "ok");
    let candidate = target_error("candidate failed");
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::TargetError);
}

#[test]
fn ignore_json_fields_do_not_diff() {
    let primary = target(200, &[], r#"{"id":"a","value":1}"#);
    let candidate = target(200, &[], r#"{"id":"b","value":1}"#);
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::Match);
}

#[test]
fn ignore_headers_do_not_diff() {
    let primary = target(200, &[("date", "one"), ("x-mode", "a")], "ok");
    let candidate = target(200, &[("date", "two"), ("x-mode", "a")], "ok");
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::Match);
}

#[test]
fn json_body_redaction_redacts_exact_diff_values() {
    let primary = target(200, &[], r#"{"token":"primary","value":1}"#);
    let candidate = target(200, &[], r#"{"token":"candidate","value":1}"#);
    let config = CompareConfig::new_with_redactions(&[], &["$.token".into()], &[], false);

    let result = compare_targets(&primary, &candidate, None, &config);

    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert_eq!(result.noise_filtered_diffs[0].path, "$.token");
    assert_eq!(
        result.noise_filtered_diffs[0].primary.as_deref(),
        Some("\"[redacted]\"")
    );
    assert_eq!(
        result.noise_filtered_diffs[0].candidate.as_deref(),
        Some("\"[redacted]\"")
    );
}

#[test]
fn json_body_redaction_handles_arrays() {
    let primary = target(200, &[], r#"{"items":[{"secret":"primary"}]}"#);
    let candidate = target(200, &[], r#"{"items":[{"secret":"candidate"}]}"#);
    let config = CompareConfig::new_with_redactions(&[], &["$.items[0].secret".into()], &[], false);

    let result = compare_targets(&primary, &candidate, None, &config);

    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert_eq!(result.noise_filtered_diffs[0].path, "$.items[0].secret");
    assert_eq!(
        result.noise_filtered_diffs[0].candidate.as_deref(),
        Some("\"[redacted]\"")
    );
}

#[test]
fn ignore_json_path_patterns_match_array_items_and_object_segments() {
    let primary = target(
        200,
        &[],
        r#"{"items":[{"id":"a","value":1}],"metadata":{"trace":"a"}}"#,
    );
    let candidate = target(
        200,
        &[],
        r#"{"items":[{"id":"b","value":1}],"metadata":{"trace":"b"}}"#,
    );
    let config = CompareConfig::new_with_patterns(
        &[],
        &["$.items[*].id".into(), "$.metadata.*".into()],
        &[],
        &[],
        &[],
        false,
    );

    let result = compare_targets(&primary, &candidate, None, &config);

    assert_eq!(result.classification, Classification::Match);
}

#[test]
fn redact_json_path_patterns_hide_matching_values() {
    let primary = target(200, &[], r#"{"items":[{"secret":"primary"}]}"#);
    let candidate = target(200, &[], r#"{"items":[{"secret":"candidate"}]}"#);
    let config =
        CompareConfig::new_with_patterns(&[], &[], &[], &["$.items[*].secret".into()], &[], false);

    let result = compare_targets(&primary, &candidate, None, &config);

    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert_eq!(result.noise_filtered_diffs[0].path, "$.items[0].secret");
    assert_eq!(
        result.noise_filtered_diffs[0].candidate.as_deref(),
        Some("\"[redacted]\"")
    );
}

#[test]
fn added_redacted_json_member_never_exposes_its_value() {
    let primary = target(200, &[], r#"{}"#);
    let candidate = target(200, &[], r#"{"token":"AUDIT_SENTINEL"}"#);
    let config = CompareConfig::new_with_redactions(&[], &["$.token".into()], &[], false);

    let result = compare_targets(&primary, &candidate, None, &config);
    let serialized = serde_json::to_string(&result).unwrap();

    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert_eq!(result.noise_filtered_diffs[0].path, "$.token");
    assert!(!serialized.contains("AUDIT_SENTINEL"));
    assert!(serialized.contains("[redacted]"));
}

#[test]
fn removed_redacted_json_member_never_exposes_its_value() {
    let primary = target(200, &[], r#"{"token":"AUDIT_SENTINEL"}"#);
    let candidate = target(200, &[], r#"{}"#);
    let config = CompareConfig::new_with_redactions(&[], &["$.token".into()], &[], false);

    let result = compare_targets(&primary, &candidate, None, &config);
    let serialized = serde_json::to_string(&result).unwrap();

    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert_eq!(result.noise_filtered_diffs[0].path, "$.token");
    assert!(!serialized.contains("AUDIT_SENTINEL"));
    assert!(serialized.contains("[redacted]"));
}

#[test]
fn added_ignored_json_member_does_not_create_a_diff() {
    let primary = target(200, &[], r#"{}"#);
    let candidate = target(200, &[], r#"{"timestamp":"volatile"}"#);
    let config = CompareConfig::new(&["$.timestamp".into()], &[], false);

    let result = compare_targets(&primary, &candidate, None, &config);

    assert_eq!(result.classification, Classification::Match);
    assert!(result.raw_candidate_diffs.is_empty());
}

#[test]
fn added_object_redacts_descendants_without_hiding_visible_diffs() {
    let primary = target(200, &[], r#"{}"#);
    let candidate = target(
        200,
        &[],
        r#"{"payload":{"token":"AUDIT_SENTINEL","visible":42}}"#,
    );
    let config = CompareConfig::new_with_redactions(&[], &["$.payload.token".into()], &[], false);

    let result = compare_targets(&primary, &candidate, None, &config);
    let serialized = serde_json::to_string(&result).unwrap();
    let paths = result
        .noise_filtered_diffs
        .iter()
        .map(|diff| diff.path.as_str())
        .collect::<Vec<_>>();

    assert_eq!(result.classification, Classification::SuspiciousDifference);
    assert!(paths.contains(&"$.payload.token"));
    assert!(paths.contains(&"$.payload.visible"));
    assert!(!serialized.contains("AUDIT_SENTINEL"));
}

#[test]
fn redaction_does_not_change_reference_noise_classification() {
    let primary = target(200, &[], r#"{"secret":{"a":1,"b":1}}"#);
    let candidate = target(200, &[], r#"{"secret":{"a":2,"b":1}}"#);
    let secondary = target(200, &[], r#"{"secret":{"a":2,"b":2}}"#);

    let plain = compare_targets(
        &primary,
        &candidate,
        Some(&secondary),
        &CompareConfig::new(&[], &[], false),
    );
    let redacted = compare_targets(
        &primary,
        &candidate,
        Some(&secondary),
        &CompareConfig::new_with_redactions(&[], &["$.secret".into()], &[], false),
    );

    assert_eq!(plain.classification, Classification::ReferenceNoise);
    assert_eq!(redacted.classification, plain.classification);
    assert!(redacted.noise_filtered_diffs.is_empty());
    assert!(serde_json::to_string(&redacted)
        .unwrap()
        .contains("[redacted]"));
}

#[test]
fn literal_dotted_key_does_not_alias_nested_key() {
    let primary = target(200, &[], r#"{"a":{"b":1},"a.b":10}"#);
    let candidate = target(200, &[], r#"{"a":{"b":1},"a.b":2}"#);
    let secondary = target(200, &[], r#"{"a":{"b":2},"a.b":10}"#);

    let result = compare_targets(
        &primary,
        &candidate,
        Some(&secondary),
        &CompareConfig::new(&[], &[], false),
    );

    assert_eq!(result.classification, Classification::SuspiciousWithNoise);
    assert_eq!(result.noise_filtered_diffs.len(), 1);
    assert_eq!(result.noise_filtered_diffs[0].path, r#"$["a.b"]"#);
    assert_eq!(result.reference_noise[0].path, "$.a.b");
}

#[test]
fn redacted_transport_header_still_uses_raw_values_for_classification() {
    let mut primary = target(200, &[("x-csrf-token", "[redacted]")], "ok");
    let mut candidate = target(200, &[("x-csrf-token", "[redacted]")], "ok");
    let mut secondary = target(200, &[("x-csrf-token", "[redacted]")], "ok");
    primary.transport_headers.insert(
        "x-csrf-token",
        http::HeaderValue::from_static("primary-secret"),
    );
    candidate.transport_headers.insert(
        "x-csrf-token",
        http::HeaderValue::from_static("candidate-secret"),
    );
    secondary.transport_headers.insert(
        "x-csrf-token",
        http::HeaderValue::from_static("secondary-secret"),
    );

    let result = compare_targets(
        &primary,
        &candidate,
        Some(&secondary),
        &CompareConfig::new(&[], &[], false),
    );

    assert_eq!(result.classification, Classification::SuspiciousWithNoise);
    assert_eq!(result.noise_filtered_diffs.len(), 1);
    assert_eq!(
        result.noise_filtered_diffs[0].candidate.as_deref(),
        Some("[redacted]")
    );
}

#[test]
fn capture_body_redacts_json_preview_but_keeps_original_hash_and_size() {
    let body = br#"{"token":"secret","value":1}"#;
    let capture = capture_body_with_redactions(body, 1024, &["$.token".into()]);

    assert_eq!(capture.size_bytes, body.len());
    assert!(capture.preview.contains(r#""token":"[redacted]""#));
    assert!(!capture.preview.contains("secret"));
    assert_eq!(
        capture.sha256,
        capture_body(body, 1024).sha256,
        "hash should stay tied to original body bytes"
    );
}

#[test]
fn capture_body_redacts_array_pattern_matches_from_json_preview() {
    let body = br#"{"items":[{"secret":"a"},{"secret":"b","visible":true}]}"#;
    let capture =
        capture_body_with_redaction_patterns(body, 1024, &[], &["$.items[*].secret".into()]);

    assert!(capture.preview.contains(r#""secret":"[redacted]""#));
    assert!(!capture.preview.contains(r#""secret":"a""#));
    assert!(!capture.preview.contains(r#""secret":"b""#));
    assert!(capture.preview.contains(r#""visible":true"#));
    assert_eq!(
        capture.sha256,
        capture_body(body, 1024).sha256,
        "hash should stay tied to original body bytes"
    );
}

#[test]
fn capture_body_redacts_object_pattern_matches_from_json_preview() {
    let body = br#"{"metadata":{"token":"secret","trace":"abc"},"value":1}"#;
    let capture = capture_body_with_redaction_patterns(body, 1024, &[], &["$.metadata.*".into()]);

    assert!(capture.preview.contains(r#""metadata""#));
    assert!(!capture.preview.contains("secret"));
    assert!(!capture.preview.contains("abc"));
    assert!(capture.preview.contains(r#""value":1"#));
}

#[test]
fn capture_body_treats_exact_redaction_paths_as_exact() {
    let body = br#"{"metadata":{"token":"secret","trace":"abc"},"value":1}"#;
    let capture = capture_body_with_redactions(body, 1024, &["$.metadata.*".into()]);

    assert!(capture.preview.contains("secret"));
    assert!(capture.preview.contains("abc"));
}

#[test]
fn non_json_body_redaction_is_unchanged() {
    let body = b"token=secret";
    let capture = capture_body_with_redactions(body, 1024, &["$.token".into()]);

    assert_eq!(capture.preview, "token=secret");
}

#[test]
fn stderr_json_diffs_redact_evidence_without_changing_classification() {
    let primary = target_with_stderr(0, &[], "", r#"{"token":"primary-secret"}"#);
    let candidate = target_with_stderr(0, &[], "", r#"{"token":"candidate-secret"}"#);
    let plain = compare_targets(
        &primary,
        &candidate,
        None,
        &CompareConfig::new(&[], &[], false),
    );
    let redacted = compare_targets(
        &primary,
        &candidate,
        None,
        &CompareConfig::new_with_redactions(&[], &["$.token".into()], &[], false),
    );
    assert_eq!(plain.classification, redacted.classification);
    let evidence = serde_json::to_string(&redacted).unwrap();
    assert!(!evidence.contains("primary-secret"));
    assert!(!evidence.contains("candidate-secret"));
    assert!(evidence.contains("[redacted]"));
}

#[test]
fn repeated_header_evidence_explains_difference_without_exposing_redacted_values() {
    let mut primary = target(200, &[("x-tag", "common")], "ok");
    let mut candidate = target(200, &[("x-tag", "common")], "ok");
    for value in ["a", "common"] {
        primary
            .transport_headers
            .append("x-tag", value.parse().unwrap());
    }
    for value in ["b", "common"] {
        candidate
            .transport_headers
            .append("x-tag", value.parse().unwrap());
    }
    let result = compare_targets(
        &primary,
        &candidate,
        None,
        &CompareConfig::new(&[], &[], false),
    );
    let diff = result
        .raw_candidate_diffs
        .iter()
        .find(|diff| diff.kind == DiffKind::Header)
        .unwrap();
    assert_eq!(diff.primary.as_deref(), Some(r#"["a","common"]"#));
    assert_eq!(diff.candidate.as_deref(), Some(r#"["b","common"]"#));
    primary
        .observation
        .headers
        .insert("x-tag".into(), "[redacted]".into());
    candidate
        .observation
        .headers
        .insert("x-tag".into(), "[redacted]".into());
    let hidden = compare_targets(
        &primary,
        &candidate,
        None,
        &CompareConfig::new(&[], &[], false),
    );
    let diff = hidden
        .raw_candidate_diffs
        .iter()
        .find(|diff| diff.kind == DiffKind::Header)
        .unwrap();
    assert_eq!(diff.primary.as_deref(), Some("[redacted]"));
    assert_eq!(diff.candidate.as_deref(), Some("[redacted]"));
    assert_eq!(result.classification, hidden.classification);
}

#[test]
fn exact_path_aliases_hide_diff_secrets_and_ignore_the_same_structure() {
    for (path, key) in [(r#"$["token"]"#, "token"), ("$.*", "*")] {
        let primary = target(200, &[], &format!(r#"{{"{key}":"primary-secret"}}"#));
        let candidate = target(200, &[], &format!(r#"{{"{key}":"candidate-secret"}}"#));
        let redacted = compare_targets(
            &primary,
            &candidate,
            None,
            &CompareConfig::new_with_redactions(&[], &[path.into()], &[], false),
        );
        assert_eq!(
            redacted.classification,
            Classification::SuspiciousDifference
        );
        let evidence = serde_json::to_string(&redacted).unwrap();
        assert!(!evidence.contains("primary-secret"), "{path}: {evidence}");
        assert!(!evidence.contains("candidate-secret"), "{path}: {evidence}");
        let ignored = compare_targets(
            &primary,
            &candidate,
            None,
            &CompareConfig::new(&[path.into()], &[], false),
        );
        assert_eq!(ignored.classification, Classification::Match, "{path}");
    }
}

#[test]
fn json_stderr_formatting_differences_remain_visible_in_evidence() {
    let primary = target_with_stderr(0, &[], "", r#"{"a":1}"#);
    let candidate = target_with_stderr(0, &[], "", r#"{ "a": 1 }"#);
    for paths in [vec![], vec!["$.absent".into()]] {
        let comparison = compare_targets(
            &primary,
            &candidate,
            None,
            &CompareConfig::new_with_redactions(&[], &paths, &[], false),
        );
        let diff = comparison
            .raw_candidate_diffs
            .iter()
            .find(|diff| diff.kind == DiffKind::Stderr)
            .unwrap();
        assert_eq!(diff.primary.as_deref(), Some(r#"{"a":1}"#));
        assert_eq!(diff.candidate.as_deref(), Some(r#"{ "a": 1 }"#));
    }
}

#[test]
fn redacted_subtrees_do_not_expose_descendant_keys_in_diff_evidence() {
    for (primary_body, candidate_body) in [
        (
            r#"{"secret":{"PRIMARY-API-KEY":1}}"#,
            r#"{"secret":{"CANDIDATE-API-KEY":2}}"#,
        ),
        (
            r#"{"secret":[{"PRIMARY-API-KEY":1}]}"#,
            r#"{"secret":[{"CANDIDATE-API-KEY":2}]}"#,
        ),
        (r#"{}"#, r#"{"secret":{"CANDIDATE-API-KEY":2}}"#),
        (r#"{"secret":{"PRIMARY-API-KEY":1}}"#, r#"{}"#),
    ] {
        let primary = target(200, &[], primary_body);
        let candidate = target(200, &[], candidate_body);
        let config = CompareConfig::new_with_redactions(&[], &["$.secret".into()], &[], false);
        let result = compare_targets(&primary, &candidate, None, &config);
        assert_eq!(result.classification, Classification::SuspiciousDifference);
        let evidence = serde_json::to_string(&result).unwrap();
        assert!(!evidence.contains("PRIMARY-API-KEY"), "{evidence}");
        assert!(!evidence.contains("CANDIDATE-API-KEY"), "{evidence}");
        assert_eq!(result.raw_candidate_diffs.len(), 1);
        assert_eq!(result.noise_filtered_diffs.len(), 1);
        assert_eq!(
            result.raw_candidate_diffs[0].primary.is_some(),
            primary_body != "{}"
        );
        assert_eq!(
            result.raw_candidate_diffs[0].candidate.is_some(),
            candidate_body != "{}"
        );
        assert!(result
            .raw_candidate_diffs
            .iter()
            .all(|diff| diff.path == "$.secret"));
        assert!(result
            .noise_filtered_diffs
            .iter()
            .all(|diff| diff.path == "$.secret"));
    }
}

fn binary_target(body: &[u8], stderr: &[u8]) -> CapturedTarget {
    let mut target = target(200, &[], "");
    target.observation.body = capture_body(body, 1024);
    target.observation.stderr = Some(capture_body(stderr, 1024));
    target.body_bytes = Bytes::copy_from_slice(body);
    target.stderr_bytes = Bytes::copy_from_slice(stderr);
    target
}

#[test]
fn different_non_utf8_output_is_not_a_match() {
    // Both bytes decode to U+FFFD, so the decoded texts are equal.
    let primary = binary_target(b"\x89PNG\xfe", b"\xfe");
    let candidate = binary_target(b"\x89PNG\xff", b"\xff");
    let result = compare_targets(&primary, &candidate, None, &config());

    assert_eq!(result.classification, Classification::SuspiciousDifference);
    let kinds: Vec<_> = result
        .raw_candidate_diffs
        .iter()
        .map(|diff| diff.kind.clone())
        .collect();
    assert_eq!(kinds, [DiffKind::Body, DiffKind::Stderr]);
    let body = &result.raw_candidate_diffs[0];
    assert_ne!(body.primary, body.candidate);

    // Line-ending and trailing-space tolerance also holds for such output.
    let crlf = binary_target(b"caf\xe9  \r\nend\r\n", b"");
    let lf = binary_target(b"caf\xe9\nend\n", b"");
    let result = compare_targets(&crlf, &lf, None, &config());
    assert_eq!(result.classification, Classification::Match);
}

#[test]
fn different_non_ascii_header_values_are_not_a_match() {
    let mut primary = target(200, &[("x-city", "[non-utf8]")], "ok");
    let mut candidate = primary.clone();
    for (target, value) in [
        (&mut primary, "K\u{f6}ln"),
        (&mut candidate, "M\u{fc}nchen"),
    ] {
        target.transport_headers.insert(
            "x-city",
            http::HeaderValue::from_bytes(value.as_bytes()).unwrap(),
        );
    }
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::SuspiciousDifference);
    let same = compare_targets(&primary, &primary.clone(), None, &config());
    assert_eq!(same.classification, Classification::Match);
}

#[test]
fn neighboring_json_numbers_are_not_a_match() {
    let primary = target(200, &[], r#"{"x":985.6906946328695}"#);
    let candidate = target(200, &[], r#"{"x":985.6906946328696}"#);
    let result = compare_targets(&primary, &candidate, None, &config());
    assert_eq!(result.classification, Classification::SuspiciousDifference);
}

#[test]
fn large_json_integers_are_compared_and_shown_with_every_digit() {
    let compare = |primary: &str, candidate: &str| {
        compare_targets(
            &target(200, &[], primary),
            &target(200, &[], candidate),
            None,
            &config(),
        )
    };
    // The candidates are the next integer and what a JavaScript client makes of the number.
    for candidate in ["12345678901234567890124", "12345678901234567000000"] {
        let result = compare(
            r#"{"key":[12345678901234567890123]}"#,
            &format!(r#"{{"key":[{candidate}]}}"#),
        );
        assert_eq!(result.classification, Classification::SuspiciousDifference);
        let diff = &result.raw_candidate_diffs[0];
        assert_eq!(diff.path, "$.key[0]");
        assert_eq!(diff.primary.as_deref(), Some("12345678901234567890123"));
        assert_eq!(diff.candidate.as_deref(), Some(candidate));
    }

    for (primary, candidate) in [
        (
            r#"{"a":"\"1","key":-12345678901234567890123}"#,
            r#"{ "key": -12345678901234567890123, "a": "\"1" }"#,
        ),
        ("[100000000000000000000]", "[1e20]"),
    ] {
        let result = compare(primary, candidate);
        assert_eq!(result.classification, Classification::Match);
    }

    let result = compare(
        r#"{"key":12345678901234567890123}"#,
        r#"{"key":"12345678901234567890123"}"#,
    );
    assert_eq!(result.classification, Classification::SuspiciousDifference);
}

#[test]
fn redacted_json_preview_keeps_large_integers() {
    let body = br#"{"key":12345678901234567890123,"token":"secret"}"#;
    let capture = capture_body_with_redactions(body, 1024, &["$.token".into()]);
    assert_eq!(
        capture.preview,
        r#"{"key":12345678901234567890123,"token":"[redacted]"}"#
    );
}
