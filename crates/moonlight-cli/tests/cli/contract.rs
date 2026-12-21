use super::*;
#[test]
fn eval_result_identifies_the_actual_detached_commits() {
    let dir = TempDir::new().unwrap();
    let repo = init_repo(dir.path(), "ok\n");
    commit_value(&repo, "candidate", "bad\n");
    let config = write_eval_config(&repo, "cat value.txt", "never");
    let result = cli()
        .args(["eval", "run", "--project"])
        .arg(config)
        .args([
            "--candidate-ref",
            "candidate",
            "--storage-path",
            &storage_path(&dir),
            "--format",
            "evaluation-result",
        ])
        .assert()
        .code(1);
    let value: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    validate_result(&value);
    assert_eq!(value["outcome"], "failed");
    for (field, branch) in [("baseline", "main"), ("candidate", "candidate")] {
        let commit = Command::new("git")
            .current_dir(&repo)
            .args(["rev-parse", branch])
            .output()
            .unwrap();
        assert_eq!(value[field]["kind"], "git-commit");
        assert_eq!(
            value[field]["identity"],
            String::from_utf8(commit.stdout).unwrap().trim()
        );
    }
}

#[test]
fn eval_result_keeps_only_valid_evidence_references() {
    let dir = TempDir::new().unwrap();
    let repo = init_repo(dir.path(), "ok\n");
    let config = write_eval_config(&repo, "cat value.txt", "never");
    let path = dir.path().join("evidence.json");
    let mut reference = serde_json::json!({
        "schemaVersion": 1, "kind": "comparison", "digest": "sha256:abc123",
        "uri": "file:///sample.json", "createdAt": "2026-03-01T10:15:00Z", "sizeBytes": 12
    });
    let run = || {
        let mut cmd = cli();
        cmd.args(["eval", "run", "--project"])
            .arg(&config)
            .args([
                "--candidate-ref",
                "main",
                "--storage-path",
                &storage_path(&dir),
                "--format",
                "evaluation-result",
                "--evidence",
            ])
            .arg(&path);
        cmd.assert()
    };
    fs::write(&path, reference.to_string()).unwrap();
    let result = run().success();
    let value: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    validate_result(&value);
    assert_eq!(value["outcome"], "passed");
    assert_eq!(value["evidence"][0], reference);
    for (field, invalid) in [
        ("digest", Value::from("missing-algorithm")),
        ("schemaVersion", Value::from(2)),
        ("createdAt", Value::from("2026-02-31T12:00:00Z")),
        ("sizeBytes", Value::from(-1)),
        ("mediaType", Value::Null),
        ("uri", Value::from("")),
    ] {
        let mut malformed = reference.clone();
        malformed[field] = invalid;
        fs::write(&path, malformed.to_string()).unwrap();
        run().code(2);
    }
    reference["context"] = serde_json::json!({
        "runId": "run-42", "attemptId": "second", "repository": "example/project",
        "sourceGitSha": "0123456789abcdef0123456789abcdef01234567",
        "candidate": {"kind": "patch", "identity": "git-tree:abc"},
        "capability": "benchmark", "scenario": "dense"
    });
    fs::write(&path, reference.to_string()).unwrap();
    let correlated = run().success();
    let value: Value = serde_json::from_slice(&correlated.get_output().stdout).unwrap();
    validate_result(&value);
    assert_eq!(value["evidence"][0], reference);
    for context in [
        serde_json::json!({}),
        serde_json::json!({"attemptId": "orphan"}),
        serde_json::json!({"sourceGitSha": "main"}),
        serde_json::json!({"candidate": {"kind": "git-commit"}}),
        serde_json::json!({"payload": "unexpected"}),
    ] {
        let mut malformed = reference.clone();
        malformed["context"] = context;
        fs::write(&path, malformed.to_string()).unwrap();
        run().code(2);
    }
    reference["payload"] = "unexpected".into();
    fs::write(&path, reference.to_string()).unwrap();
    run().code(2);
}

fn validate_result(value: &Value) {
    let evidence: Value = serde_json::from_str(include_str!(
        "../../../../contracts/agent-contracts/evidence-v1.schema.json"
    ))
    .unwrap();
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../contracts/agent-contracts/evaluation-result-v1.schema.json"
    ))
    .unwrap();
    let registry = jsonschema::Registry::new()
        .add("urn:agent-contracts:evidence:v1", &evidence)
        .unwrap()
        .prepare()
        .unwrap();
    let validator = jsonschema::options()
        .with_registry(&registry)
        .should_validate_formats(true)
        .build(&schema)
        .unwrap();
    validator.validate(value).unwrap();
}

#[test]
fn eval_result_patch_tracks_the_tree_and_effective_policy() {
    let dir = TempDir::new().unwrap();
    let repo = init_repo(dir.path(), "ok\n");
    let config = write_eval_config(
        &repo,
        "git diff --cached --exit-code && cat value.txt",
        "never",
    );
    let run = |path: &Path, jobs: &str| {
        let result = cli()
            .args(["eval", "run", "--project"])
            .arg(&config)
            .arg("--candidate-patch")
            .arg(path)
            .args([
                "--storage-path",
                &storage_path(&dir),
                "--format",
                "evaluation-result",
                "--jobs",
                jobs,
            ])
            .assert()
            .code(1);
        let value: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
        validate_result(&value);
        assert_eq!(value["candidate"]["kind"], "patch");
        assert_eq!(value["outcome"], "failed");
        (
            value["candidate"]["identity"].clone(),
            value["evaluator"]["configurationDigest"].clone(),
        )
    };
    let patch = write_value_patch(&repo, "first\n");
    let first = run(&patch, "1");
    let renamed = repo.join("moved.patch");
    fs::rename(&patch, &renamed).unwrap();
    assert_eq!(first, run(&renamed, "1"));
    assert_ne!(first.1, run(&renamed, "2").1);
    let second = run(&write_value_patch(&repo, "second\n"), "1");
    assert_ne!(first.0, second.0);
    assert_eq!(first.1, second.1);
}

#[test]
fn eval_result_target_invocation_failure_is_an_error() {
    let dir = TempDir::new().unwrap();
    let repo = init_repo(dir.path(), "ok\n");
    let config = write_eval_config(&repo, "cat value.txt", "never");
    let text = fs::read_to_string(&config).unwrap().replace(
        "command = \"cat value.txt\"",
        "argv = [\"./missing-program\"]",
    );
    fs::write(&config, text).unwrap();
    let result = cli()
        .args(["eval", "run", "--project"])
        .arg(config)
        .args([
            "--candidate-ref",
            "main",
            "--storage-path",
            &storage_path(&dir),
            "--format",
            "evaluation-result",
        ])
        .assert()
        .code(1);
    let value: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    validate_result(&value);
    assert_eq!(value["outcome"], "error");
}

#[test]
fn eval_result_classifies_noise_and_errors_independently_of_order() {
    use moonlight_cli::evaluation_result::comparison_outcome;
    use moonlight_core::Classification::*;
    for (runs, expected) in [
        (vec![], "inconclusive"),
        (vec![Match], "passed"),
        (vec![Match, ReferenceNoise], "inconclusive"),
        (vec![ReferenceNoise, SuspiciousWithNoise], "failed"),
        (vec![SuspiciousDifference, TargetError], "error"),
    ] {
        assert_eq!(comparison_outcome(&runs), expected);
        assert_eq!(comparison_outcome(runs.iter().rev()), expected);
    }
}
