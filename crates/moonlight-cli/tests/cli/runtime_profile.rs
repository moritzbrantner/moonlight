use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn runtime_policy_is_available_on_the_public_evaluator() {
    Command::cargo_bin("moonlight-runtime-profile")
        .unwrap()
        .args(["--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--policy"));
}

#[cfg(unix)]
mod policy {
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::{Path, PathBuf},
    };

    use assert_cmd::Command;
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256};

    struct Fixture {
        directory: tempfile::TempDir,
        profiler: PathBuf,
        policy: Value,
    }

    impl Fixture {
        fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let profiler = directory.path().join("runtime-profiler");
            // Ordinary tests use a double at the external executable seam.
            // Opt-in validation below can run the exact same bundles through
            // the actual producer without a network dependency in this suite.
            let script = r#"#!/bin/sh
set -eu
[ "$1" = evidence-reference ] && [ "$2" = --bundle ] && [ "$4" = --uri ]
cat "$3/reference.json"
"#;
            fs::write(&profiler, script).unwrap();
            fs::set_permissions(&profiler, fs::Permissions::from_mode(0o755)).unwrap();
            let mut points = Vec::new();
            for (scale, reference_value, candidate_value) in [(4, 10.0, 10.0), (16, 40.0, 160.0)] {
                let mut reference = Vec::new();
                let mut candidate = Vec::new();
                for repeat in 0..2 {
                    reference.push(bundle(
                        directory.path(),
                        scale,
                        false,
                        repeat,
                        reference_value,
                    ));
                    candidate.push(bundle(
                        directory.path(),
                        scale,
                        true,
                        repeat,
                        candidate_value,
                    ));
                }
                points.push(json!({"dimensions": {"clients":scale, "zones":1}, "reference":reference, "candidate":candidate}));
            }
            let policy = json!({
                "minimum_samples":6,
                "sweep_dimension":"clients",
                "metrics":{"process.wall_time":{"kind":"advisory","noise_floor":0.5,"maximum_growth_ratio":1.5}},
                "points":points
            });
            Self {
                directory,
                profiler,
                policy,
            }
        }

        fn command(&self, format: &str) -> Command {
            let config = self.directory.path().join("policy.json");
            fs::write(&config, serde_json::to_vec(&self.policy).unwrap()).unwrap();
            let profiler = std::env::var_os("MOONLIGHT_TEST_RUNTIME_PROFILER")
                .map(PathBuf::from)
                .unwrap_or_else(|| self.profiler.clone());
            let mut command = Command::cargo_bin("moonlight-runtime-profile").unwrap();
            command
                .args(["--format", format, "--policy"])
                .arg(config)
                .arg("--runtime-profiler")
                .arg(profiler);
            command
        }

        fn result(&self, code: i32) -> Value {
            let assert = self.command("json").assert().code(code);
            serde_json::from_slice(&assert.get_output().stdout).unwrap()
        }
    }

    fn sha(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    fn bundle(base: &Path, scale: u64, candidate: bool, repeat: u64, duration: f64) -> Value {
        let id = format!("{scale}-{candidate}-{repeat}");
        let directory = base.join(&id);
        fs::create_dir(&directory).unwrap();
        let fingerprint = "synthetic-hardware";
        let fingerprint_schema = "runtime-profiler/environment-fingerprint/v1";
        let workload_digest = format!("fixture-scenario-{scale}");
        let source = json!({"git_sha":null,"dirty":null});
        let shares = (1..=7)
            .map(|index| {
                let weight = if scale == 16 && candidate {
                    100 - index
                } else {
                    10
                };
                json!({"id":format!("hot{index}"),"symbol":format!("server::tick_{index}"),
                "source_file":null,"line":null,"metric":"samples","unit":"count",
                "weight":weight,"samples":weight,"confidence":"fixture",
                "evidence_ref":"native-perf-report.tsv"})
            })
            .collect::<Vec<_>>();
        let mut files = Vec::new();
        let mut write = |path, value: &Value| {
            let bytes = serde_json::to_vec(value).unwrap();
            fs::write(directory.join(path), &bytes).unwrap();
            files.push(json!({"path":path,"media_type":"application/json","sha256":sha(&bytes)}));
        };
        write(
            "scenario.json",
            &json!({
                "schema_version":"runtime-profiler/scenario-evidence/v1",
                "id":"fixture","digest":workload_digest,
                "target":{"target_type":"command","program":"server","argument_count":2,
                    "working_directory_set":true,"inherited_environment_names":[]},
                "run":{"warmup_iterations":1,"measurement_iterations":3,"timeout_seconds":10},
                "collectors":["process","native-perf"]
            }),
        );
        write(
            "environment.json",
            &json!({
                "schema_version":"runtime-profiler/environment/v1","fingerprint":fingerprint,
                "environment_fingerprint_schema_version":fingerprint_schema,"operating_system":"linux",
                "architecture":"x86_64","kernel_release":null,"logical_cpu_count":8,"source":source
            }),
        );
        write(
            "metrics.json",
            &json!({
                "schema_version":"runtime-profiler/metrics/v1","scenario_id":"fixture",
                "samples":(0..3).map(|iteration| json!({"iteration":iteration,"duration_ms":duration,
                    "max_rss_kib":null,"exit_code":0,"timed_out":false,"succeeded":true})).collect::<Vec<_>>(),
                "metrics":[{"id":"process.wall_time","unit":"ms","preferred_direction":"lower",
                    "statistics":{"sample_count":3,"minimum":duration - 1.0,"maximum":duration + 1.0,
                        "mean":duration,"median":duration,"p95":duration}}]
            }),
        );
        write(
            "hotspots.json",
            &json!({
                "schema_version":"runtime-profiler/hotspots/v1","status":"collected","reason":"fixture",
                "collector":"native-perf","tool_version":"perf fixture","event":"cycles","metric":"samples",
                "unit":"count","sample_period":100,"symbolization_mode":"fixture",
                "target_toolchain_kind":"rust","target_toolchain_fingerprint_schema_version":"fixture",
                "target_toolchain_fingerprint":"fixture","total_weight":1000,"total_samples":1000,
                "hotspots":shares
            }),
        );
        write(
            "agent-guidance.json",
            &json!({"schema_version":"runtime-profiler/agent-guidance/v1",
            "scenario_id":"fixture","observations":[],"constraints":[],"evidence_refs":[]}),
        );
        let report = b"fixture-normalized-report\n";
        fs::write(directory.join("native-perf-report.tsv"), report).unwrap();
        files.push(json!({"path":"native-perf-report.tsv","media_type":"text/tab-separated-values","sha256":sha(report)}));
        let manifest = serde_json::to_vec(&json!({
            "schema_version":"runtime-profiler/bundle-manifest/v1","bundle_id":id,
            "created_unix_ms":0,"scenario_id":"fixture","scenario_digest":workload_digest,
            "environment_fingerprint_schema_version":fingerprint_schema,
            "environment_fingerprint":fingerprint,"source":source,"files":files
        }))
        .unwrap();
        let digest = format!("sha256:{}", sha(&manifest));
        fs::write(directory.join("manifest.json"), manifest).unwrap();
        let uri = format!("fixture:{id}");
        fs::write(
            directory.join("reference.json"),
            serde_json::to_vec(&json!({
                "schemaVersion":1,"uri":uri,"digest":digest,"kind":"runtime-profile-bundle",
                "createdAt":"1970-01-01T00:00:00Z"
            }))
            .unwrap(),
        )
        .unwrap();
        let work = serde_json::to_vec(&json!({"runtime_digest":digest,"metrics":{
            "work.operations":{"unit":"count","preferred_direction":"lower","samples":[scale,scale,scale]}
        }})).unwrap();
        let work_path = format!("{id}/work.json");
        fs::write(base.join(&work_path), &work).unwrap();

        json!({"bundle":id,"uri":uri,"context":{"hardware":"machine","build":"release x86_64 features=[]",
            "measurement":"warmup=1; measured=3; workload=fixture/v1"},
            "work":{"path":work_path,"evidence":{"schemaVersion":1,"kind":"deterministic-work",
                "uri":format!("{uri}/work"),"digest":format!("sha256:{}",sha(&work)),
                "createdAt":"1970-01-01T00:00:00Z"}}})
    }

    #[test]
    fn runtime_policy_reports_advisory_cliff_and_bounded_hotspot_deltas() {
        let fixture = Fixture::new();
        let result = fixture.result(3);
        assert_eq!(result["schemaVersion"], 1);
        assert_eq!(result["outcome"], "inconclusive");
        assert_eq!(result["baseline"]["kind"], "evidence-bundle");
        assert_eq!(result["evaluator"]["component"], "moonlight");
        assert_eq!(result["evidence"].as_array().unwrap().len(), 16);
        let metrics = &result["metrics"];
        assert_eq!(
            metrics["point.16.metric.process.wall_time.candidate.samples"],
            6
        );
        assert_eq!(
            metrics["point.16.metric.process.wall_time.candidate.cost_per_unit"],
            10.0
        );
        assert_eq!(
            metrics
                ["point.16.metric.process.wall_time.scaling_from_4.candidate_vs_reference_growth"],
            4.0
        );
        assert_eq!(
            metrics["point.16.metric.process.wall_time.scaling_from_4.status"],
            "scaling anomaly hypothesis"
        );
        assert_eq!(
            metrics["point.16.metric.process.wall_time.scaling_from_4.recommended_next_scale"],
            10
        );
        assert_eq!(metrics["point.16.hotspots.reported"], 5);
        assert_eq!(metrics["point.16.hotspots.1.symbol"], "server::tick_1");
        assert_eq!(
            metrics["point.16.hotspots.1.interpretation"],
            "bottleneck hypothesis"
        );
        fixture
            .command("text")
            .assert()
            .code(3)
            .stdout(predicates::str::contains("scaling anomaly hypothesis"))
            .stdout(predicates::str::contains("server::tick_1"))
            .stdout(predicates::str::contains("Evidence: fixture:16-true-0"));
    }

    #[test]
    fn runtime_policy_blocks_deterministic_work_and_keeps_missing_evidence_inconclusive() {
        let mut fixture = Fixture::new();
        fixture.policy["metrics"]["work.operations"] = json!({"kind":"deterministic","limit":16});
        assert_eq!(fixture.result(0)["outcome"], "passed");
        fixture.policy["metrics"]["work.operations"]["limit"] = json!(15);
        let failed = fixture.result(2);
        assert_eq!(
            failed["metrics"]["point.16.metric.work.operations.status"],
            "work contract failed"
        );
        fixture.policy["points"][1]["candidate"][0]["context"]["hardware"] = json!("different");
        let incomparable = fixture.result(3);
        assert_eq!(
            incomparable["metrics"]["point.16.status"],
            "incomparable build, hardware, or measurement context"
        );
        fixture.policy["points"][1]["candidate"][0]["context"]["hardware"] = json!("machine");

        for replica in 0..2 {
            fixture.policy["points"][1]["candidate"][replica]
                .as_object_mut()
                .unwrap()
                .remove("work");
        }
        let incomplete = fixture.result(3);
        assert_eq!(
            incomplete["metrics"]["point.16.metric.work.operations.status"],
            "candidate: missing work.operations"
        );

        fixture.policy["points"][1]["candidate"][0] =
            bundle(fixture.directory.path(), 17, true, 0, 170.0);
        let mismatched = fixture.result(3);
        assert_eq!(
            mismatched["metrics"]["point.16.status"],
            "incomparable scenario identity"
        );
    }
}
