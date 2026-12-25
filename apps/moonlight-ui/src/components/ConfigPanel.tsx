import type { ReactNode } from "react";
import type { AppConfig } from "../types";
import { formatDuration, formatNumber } from "../utils/format";

type ConfigPanelProps = {
  config: AppConfig | null;
};

const TIMING: Record<AppConfig["response_timing"], string> = {
  wait_all: "after every side has answered",
  return_selected: "as soon as the chosen side has answered"
};

function listOf(values: string[]) {
  return values.length > 0 ? values.join(", ") : "none";
}

function rowsOf(config: AppConfig): [string, ReactNode][] {
  const runs = config.retention_max_runs;
  const bytes = config.retention_max_bytes;
  return [
    ["Reference address", config.primary_url],
    ["Candidate address", config.candidate_url],
    ["Second reference address", config.enable_secondary ? config.secondary_url : "not used"],
    ["Answer sent to the client", `${config.return_target}, ${TIMING[config.response_timing]}`],
    ["If that side fails", config.return_fallback === "none" ? "no other side" : "reference"],
    ["Time limit per side", formatDuration(config.target_timeout_ms)],
    ["Ignored answer fields", listOf(config.ignore_json_paths)],
    ["Ignored field patterns", listOf(config.ignore_json_path_patterns)],
    ["Ignored headers", listOf(config.ignore_headers)],
    ["Error output", config.ignore_stderr ? "ignored" : "compared"],
    ["Hidden answer fields", listOf(config.redact_json_paths)],
    ["Hidden query parameters", listOf(config.redact_query_params)],
    ["Stored part of an answer", `up to ${formatNumber(config.max_body_capture_bytes)} bytes`],
    ["Largest request", `${formatNumber(config.max_request_body_bytes)} bytes`],
    ["Allowed browser origins", listOf(config.cors_origins)],
    [
      "Kept comparisons",
      runs === null && bytes === null
        ? "all"
        : [
            runs !== null && `${formatNumber(runs)} at most`,
            bytes !== null && `${formatNumber(bytes)} bytes at most`
          ]
            .filter(Boolean)
            .join(", ")
    ]
  ];
}

export function ConfigPanel({ config }: ConfigPanelProps) {
  return (
    <details className="config-panel">
      <summary>
        <h2>Proxy settings</h2>
      </summary>
      {config ? (
        <dl>
          {rowsOf(config).map(([name, value]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      ) : (
        <p className="empty">The settings could not be loaded.</p>
      )}
    </details>
  );
}
