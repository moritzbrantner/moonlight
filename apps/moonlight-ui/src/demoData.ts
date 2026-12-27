import type {
  Adapter,
  AppConfig,
  Classification,
  ComparisonRun,
  ComparisonRunListItem,
  DiffEntry,
  DiffKind,
  RunReviewState,
  StatsSummary,
  TargetObservation
} from "./types";

const now = new Date("2026-06-13T12:00:00.000Z");

function body(preview: string) {
  return {
    size_bytes: preview.length,
    sha256: "demo",
    preview,
    truncated: false
  };
}

function observation(status: number, preview: string, latency_ms: number): TargetObservation {
  return {
    status,
    headers: {
      "content-type": "application/json"
    },
    body: body(preview),
    stderr: null,
    latency_ms,
    error: null
  };
}

function commandOutput(exitCode: number, stdout: string, latency_ms: number): TargetObservation {
  return { ...observation(exitCode, stdout, latency_ms), headers: {} };
}

/** Moonlight records the candidate and the second reference against the primary separately. */
function candidateDiff(
  kind: DiffKind,
  path: string,
  primary: string | null,
  candidate: string | null
): DiffEntry {
  return {
    kind,
    path,
    primary,
    candidate,
    secondary: null,
    message: `primary ${kind} differs from candidate`
  };
}

function referenceDiff(path: string, primary: string, secondary: string): DiffEntry {
  return {
    kind: "body",
    path,
    primary,
    candidate: null,
    secondary,
    message: "primary body differs from secondary"
  };
}

function order(total: number, region: string) {
  const items = Array.from({ length: 12 }, (_, index) => ({
    sku: `demo-${100 + index}`,
    quantity: (index % 3) + 1
  }));
  return JSON.stringify({ status: "ok", total, region, items });
}

function testOutput(rounding: string, result: string) {
  return [
    "running 3 tests",
    "test adds_numbers ... ok",
    `test rounds_half_up ... ${rounding}`,
    "test parses_input ... ok",
    "",
    `test result: ${result}`
  ].join("\n");
}

const passingTests = testOutput("ok", "ok. 3 passed; 0 failed");
const failingTests = testOutput("FAILED", "FAILED. 2 passed; 1 failed");
const timeoutMessage = "candidate request timed out after 2000 ms";
const timeoutDiffs = [
  candidateDiff("target_error", "$target_error", null, timeoutMessage),
  candidateDiff("status", "$status", "200", null)
];

export const demoConfig: AppConfig = {
  bind_addr: "127.0.0.1:8080",
  primary_url: "https://primary.example.test",
  candidate_url: "https://candidate.example.test",
  secondary_url: "https://secondary.example.test",
  enable_secondary: true,
  return_target: "primary",
  return_fallback: "none",
  response_timing: "wait_all",
  max_body_capture_bytes: 8192,
  max_request_body_bytes: 10485760,
  redact_headers: [
    "authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "proxy-authorization",
    "x-auth-token",
    "x-csrf-token"
  ],
  redact_json_paths: [],
  redact_json_path_patterns: ["$.items[*].secret"],
  redact_query_params: [
    "token",
    "access_token",
    "id_token",
    "api_key",
    "key",
    "secret",
    "password"
  ],
  ignore_json_paths: ["$.generated_at"],
  ignore_json_path_patterns: ["$.items[*].id"],
  ignore_headers: ["date"],
  ignore_stderr: false,
  target_timeout_ms: 2000,
  storage_path: "data/moonlight/http-runs.jsonl",
  review_state_path: "data/moonlight/review-state.json",
  cors_origins: ["http://127.0.0.1:5173", "http://localhost:5173"],
  retention_max_runs: null,
  retention_max_bytes: null
};

export const demoRuns: ComparisonRun[] = [
  {
    id: "demo-regression",
    timestamp: now.toISOString(),
    adapter: "http",
    input: {
      method: "GET",
      path: "/regression",
      query: null
    },
    request_headers: {
      accept: "application/json"
    },
    request_body: body(""),
    primary: observation(200, '{"status":"ok","value":42}', 18),
    candidate: observation(200, '{"status":"ok","value":43}', 24),
    secondary: observation(200, '{"status":"ok","value":42}', 21),
    comparison: {
      classification: "suspicious_difference",
      raw_candidate_diffs: [candidateDiff("body", "$.value", "42", "43")],
      reference_noise: [],
      noise_filtered_diffs: [candidateDiff("body", "$.value", "42", "43")],
      raw_diff_summary: "candidate: 1 diff(s)",
      noise_summary: "no reference noise diffs"
    }
  },
  {
    id: "demo-noisy-regression",
    timestamp: new Date(now.getTime() - 21_000).toISOString(),
    adapter: "http",
    input: {
      method: "GET",
      path: "/noisy-regression",
      query: null
    },
    request_headers: {
      accept: "application/json"
    },
    request_body: body(""),
    primary: observation(200, order(42, "eu-primary"), 22),
    candidate: observation(200, order(99, "eu-primary"), 19),
    secondary: observation(200, order(42, "eu-secondary"), 25),
    comparison: {
      classification: "suspicious_with_noise",
      raw_candidate_diffs: [candidateDiff("body", "$.total", "42", "99")],
      reference_noise: [referenceDiff("$.region", '"eu-primary"', '"eu-secondary"')],
      noise_filtered_diffs: [candidateDiff("body", "$.total", "42", "99")],
      raw_diff_summary: "candidate: 1 diff(s)",
      noise_summary: "reference noise: 1 diff(s)"
    }
  },
  {
    id: "demo-noise",
    timestamp: new Date(now.getTime() - 42_000).toISOString(),
    adapter: "http",
    input: {
      method: "GET",
      path: "/noise",
      query: "demo=true"
    },
    request_headers: {
      accept: "application/json"
    },
    request_body: body(""),
    primary: observation(200, '{"status":"ok","value":42,"region":"eu-primary"}', 19),
    candidate: observation(200, '{"status":"ok","value":42,"region":"eu-secondary"}', 20),
    secondary: observation(200, '{"status":"ok","value":42,"region":"eu-secondary"}', 23),
    comparison: {
      classification: "reference_noise",
      raw_candidate_diffs: [candidateDiff("body", "$.region", '"eu-primary"', '"eu-secondary"')],
      reference_noise: [referenceDiff("$.region", '"eu-primary"', '"eu-secondary"')],
      noise_filtered_diffs: [],
      raw_diff_summary: "candidate: 1 diff(s)",
      noise_summary: "reference noise: 1 diff(s)"
    }
  },
  {
    id: "demo-project",
    timestamp: new Date(now.getTime() - 64_000).toISOString(),
    adapter: "project",
    input: {
      eval_id: "demo-eval",
      project: "price-calculator",
      check_id: "unit-tests",
      check_name: "Unit tests",
      repo: "price-calculator",
      baseline_ref: "main",
      candidate_source: "agent.patch",
      primary_command: "cargo test --quiet",
      candidate_command: "cargo test --quiet",
      secondary_command: null
    },
    request_headers: {},
    request_body: body(""),
    primary: commandOutput(0, passingTests, 812),
    candidate: commandOutput(101, failingTests, 845),
    secondary: null,
    comparison: {
      classification: "suspicious_difference",
      raw_candidate_diffs: [
        candidateDiff("status", "$status", "0", "101"),
        candidateDiff("body", "$body", passingTests, failingTests)
      ],
      reference_noise: [],
      noise_filtered_diffs: [
        candidateDiff("status", "$status", "0", "101"),
        candidateDiff("body", "$body", passingTests, failingTests)
      ],
      raw_diff_summary: "candidate: 2 diff(s)",
      noise_summary: "no reference noise diffs"
    }
  },
  {
    id: "demo-cli",
    timestamp: new Date(now.getTime() - 86_000).toISOString(),
    adapter: "cli",
    input: {
      primary_command: "printf '{\"value\":42}\\n'",
      candidate_command: "printf '{\"value\":42}\\n'",
      secondary_command: "printf '{\"value\":42}\\n'"
    },
    request_headers: {},
    request_body: body(""),
    primary: commandOutput(0, '{"value":42}', 8),
    candidate: commandOutput(0, '{"value":42}', 9),
    secondary: commandOutput(0, '{"value":42}', 8),
    comparison: {
      classification: "match",
      raw_candidate_diffs: [],
      reference_noise: [],
      noise_filtered_diffs: [],
      raw_diff_summary: "no candidate diffs",
      noise_summary: "no reference noise diffs"
    }
  },
  {
    id: "demo-timeout",
    timestamp: new Date(now.getTime() - 132_000).toISOString(),
    adapter: "http",
    input: {
      method: "GET",
      path: "/slow-candidate",
      query: null
    },
    request_headers: {
      accept: "application/json"
    },
    request_body: body(""),
    primary: observation(200, '{"status":"ok"}', 17),
    candidate: {
      ...observation(0, "", 2001),
      status: null,
      headers: {},
      error: timeoutMessage
    },
    secondary: observation(200, '{"status":"ok"}', 19),
    comparison: {
      classification: "target_error",
      raw_candidate_diffs: timeoutDiffs,
      reference_noise: [],
      noise_filtered_diffs: timeoutDiffs,
      raw_diff_summary: "candidate: 2 diff(s)",
      noise_summary: "no reference noise diffs"
    }
  }
];

export const demoRunList: ComparisonRunListItem[] = demoRuns.map((run) => ({
  id: run.id,
  timestamp: run.timestamp,
  adapter: run.adapter,
  input: run.input,
  primary_status: run.primary.status,
  candidate_status: run.candidate.status,
  secondary_status: run.secondary?.status ?? null,
  classification: run.comparison.classification,
  primary_latency_ms: run.primary.latency_ms,
  candidate_latency_ms: run.candidate.latency_ms,
  secondary_latency_ms: run.secondary?.latency_ms ?? null,
  diff_count: run.comparison.noise_filtered_diffs.length,
  noise_count: run.comparison.reference_noise.length
}));

function countType(adapter: Adapter) {
  return demoRunList.filter((run) => run.adapter === adapter).length;
}

function countRuns(classification: Classification) {
  return demoRunList.filter((run) => run.classification === classification).length;
}

function average(values: (number | null)[]) {
  const known = values.filter((value) => value !== null);
  return known.reduce((sum, value) => sum + value, 0) / known.length;
}

export const demoStats: StatsSummary = {
  total_runs: demoRuns.length,
  matches: countRuns("match"),
  suspicious_differences: countRuns("suspicious_difference"),
  reference_noise: countRuns("reference_noise"),
  suspicious_with_noise: countRuns("suspicious_with_noise"),
  target_errors: countRuns("target_error"),
  adapters: {
    http: countType("http"),
    cli: countType("cli"),
    project: countType("project")
  },
  latency: {
    primary_avg_ms: average(demoRunList.map((run) => run.primary_latency_ms)),
    candidate_avg_ms: average(demoRunList.map((run) => run.candidate_latency_ms)),
    secondary_avg_ms: average(demoRunList.map((run) => run.secondary_latency_ms))
  },
  latest_runs: demoRunList
};

export const demoReviewStates: Record<string, RunReviewState> = {
  "demo-noise": {
    run_id: "demo-noise",
    status: "ignored",
    note: "Depends on which server answered.",
    tags: [],
    updated_at: new Date(now.getTime() - 30_000).toISOString()
  }
};
