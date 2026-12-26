import { Activity, GitBranch } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import {
  CLI_BENCHMARK_HISTORY_URL,
  CLI_BENCHMARK_PUBLISHED_LATEST_URL,
  argvCaseReductionPercent,
  cliBenchmark as committedCliBenchmark,
  httpBenchmark,
  isCliBenchmarkHistory,
  isCliBenchmarkReport,
  preferredCliComparison,
  type CliBenchmarkHistory,
  type CliBenchmarkHistoryEntry,
  type CliToolComparison
} from "../benchmarkData";
import type { Page } from "../navigation";
import { usesDemoData } from "../api";
import { countOf, formatMs, formatNumber } from "../utils/format";
import { VERDICTS, VERDICT_TEXT, verdictLabel } from "../utils/verdict";
import { BenchmarkSection } from "./BenchmarkSection";
import { CliBenchmarkRow } from "./CliBenchmarkRow";
import { CopyBlock } from "./CopyBlock";
import { HttpBenchmarkRow } from "./HttpBenchmarkRow";
import { VerdictPill } from "./VerdictPill";

type OverviewPageProps = {
  onNavigate: (page: Page) => void;
};

const COMPARE_COMMAND = `moonlight run \\
  --primary-argv '["printf","%s\\n","{\\"value\\":42}"]' \\
  --candidate-argv '["printf","%s\\n","{\\"value\\":43}"]'`;

function shortCommit(commit: string) {
  return commit.slice(0, 8);
}

function benchmarkCommitUrl(commit: string) {
  return `https://github.com/moritzbrantner/moonlight/commit/${commit}`;
}

function historyChartEntries(history: CliBenchmarkHistory | null) {
  if (!history) {
    return [];
  }
  return history.entries
    .filter(
      (entry) =>
        entry.shell?.case_p95_ms != null &&
        Number.isFinite(entry.shell.case_p95_ms) &&
        entry.argv?.case_p95_ms != null &&
        Number.isFinite(entry.argv.case_p95_ms)
    )
    .slice(-60);
}

function chartPolyline(
  entries: CliBenchmarkHistoryEntry[],
  value: (entry: CliBenchmarkHistoryEntry) => number,
  maxValue: number
) {
  const width = 720;
  const height = 220;
  const left = 42;
  const right = 16;
  const top = 18;
  const bottom = 34;
  const plotWidth = width - left - right;
  const plotHeight = height - top - bottom;
  const divisor = Math.max(entries.length - 1, 1);

  return entries
    .map((entry, index) => {
      const x = left + (index / divisor) * plotWidth;
      const y = top + (1 - value(entry) / maxValue) * plotHeight;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

function CliPerformanceHistory({ history }: { history: CliBenchmarkHistory | null }) {
  const entries = useMemo(() => historyChartEntries(history), [history]);

  if (!history) {
    return (
      <div className="benchmark-history benchmark-history--pending">
        The history of earlier measurements could not be loaded. The numbers below are the ones
        stored in the repository.
      </div>
    );
  }

  if (entries.length === 0) {
    return (
      <div className="benchmark-history benchmark-history--pending">
        There are no earlier measurements to compare yet.
      </div>
    );
  }

  const values = entries.flatMap((entry) => [entry.shell!.case_p95_ms!, entry.argv!.case_p95_ms!]);
  const maxValue = Math.max(...values, 1) * 1.08;
  const shellPoints = chartPolyline(entries, (entry) => entry.shell!.case_p95_ms!, maxValue);
  const argvPoints = chartPolyline(entries, (entry) => entry.argv!.case_p95_ms!, maxValue);
  const first = entries[0];
  const latest = entries[entries.length - 1];

  return (
    <figure className="benchmark-history">
      <div className="benchmark-history__heading">
        <div>
          <strong>Time per comparison on the last commits (p95)</strong>
          <span>Up to 60 commits on the main branch.</span>
        </div>
        <a href={benchmarkCommitUrl(latest.commit)}>latest {shortCommit(latest.commit)}</a>
      </div>
      <svg
        className="benchmark-history__chart"
        viewBox="0 0 720 220"
        role="img"
        aria-label="CLI p95 latency history comparing shell commands with direct argv"
      >
        <line x1="42" y1="186" x2="704" y2="186" className="benchmark-history__axis" />
        <line x1="42" y1="18" x2="42" y2="186" className="benchmark-history__axis" />
        <text x="6" y="24" className="benchmark-history__axis-label">
          {formatNumber(maxValue, 1)} ms
        </text>
        <text x="20" y="190" className="benchmark-history__axis-label">
          0
        </text>
        <polyline
          points={shellPoints}
          className="benchmark-history__line benchmark-history__line--shell"
        />
        <polyline
          points={argvPoints}
          className="benchmark-history__line benchmark-history__line--argv"
        />
        <text x="42" y="210" className="benchmark-history__commit-label">
          {shortCommit(first.commit)}
        </text>
        <text x="704" y="210" textAnchor="end" className="benchmark-history__commit-label">
          {shortCommit(latest.commit)}
        </text>
      </svg>
      <figcaption className="benchmark-history__legend">
        <span>
          <i className="benchmark-history__key benchmark-history__key--argv" />
          argument list (argv)
        </span>
        <span>
          <i className="benchmark-history__key benchmark-history__key--shell" />
          through a shell
        </span>
        {entries.length === 1 ? (
          <span>one commit so far</span>
        ) : (
          <span>{entries.length} commits</span>
        )}
      </figcaption>
    </figure>
  );
}

export function OverviewPage({ onNavigate }: OverviewPageProps) {
  const [cliBenchmark, setCliBenchmark] = useState(committedCliBenchmark);
  const [cliHistory, setCliHistory] = useState<CliBenchmarkHistory | null>(null);
  const [usingPublishedCliEvidence, setUsingPublishedCliEvidence] = useState(false);

  useEffect(() => {
    let active = true;

    async function loadPublishedEvidence() {
      const [latestResult, historyResult] = await Promise.allSettled([
        fetch(CLI_BENCHMARK_PUBLISHED_LATEST_URL, { cache: "no-store" }).then(async (response) => {
          if (!response.ok) {
            throw new Error(`Published CLI benchmark returned ${response.status}.`);
          }
          return response.json() as Promise<unknown>;
        }),
        fetch(CLI_BENCHMARK_HISTORY_URL, { cache: "no-store" }).then(async (response) => {
          if (!response.ok) {
            throw new Error(`CLI benchmark history returned ${response.status}.`);
          }
          return response.json() as Promise<unknown>;
        })
      ]);

      if (!active) {
        return;
      }
      if (latestResult.status === "fulfilled" && isCliBenchmarkReport(latestResult.value)) {
        setCliBenchmark(latestResult.value);
        setUsingPublishedCliEvidence(true);
      }
      if (historyResult.status === "fulfilled" && isCliBenchmarkHistory(historyResult.value)) {
        setCliHistory(historyResult.value);
      }
    }

    void loadPublishedEvidence();
    return () => {
      active = false;
    };
  }, []);

  const httpTargets = ["moonlight", "diffy_b", "diffy_c"]
    .map((key) => httpBenchmark.targets[key])
    .filter(Boolean);
  const configuredCliTargets = cliBenchmark.config.targets?.length
    ? cliBenchmark.config.targets
    : Object.keys(cliBenchmark.comparisons);
  const cliTools = configuredCliTargets
    .map((key) => [key, cliBenchmark.comparisons[key]] as const)
    .filter((entry): entry is readonly [string, CliToolComparison] => Boolean(entry[1]));
  const measuredCliTools = cliTools.filter(([, comparison]) => comparison.status === "ok");
  const skippedCliTools = cliTools.filter(([, comparison]) => comparison.status !== "ok");
  const preferredCli = preferredCliComparison(cliBenchmark);
  const argvP95Reduction = argvCaseReductionPercent(cliBenchmark, "p95");
  const shellP95 = cliBenchmark.comparisons.moonlight?.case_latency_ms.p95 ?? null;
  const argvP95 = cliBenchmark.comparisons["moonlight-argv"]?.case_latency_ms.p95 ?? null;

  return (
    <div className="overview-page">
      <section className="overview-hero">
        <div className="hero__content">
          <h1>Check that a new version still answers like the old one.</h1>
          <p className="hero__lede">
            Moonlight sends the same HTTP request or command to a version you trust and to a new
            one. It compares the answers and tells you which differences are real and which values
            change on every call anyway.
          </p>
          <div className="hero__actions">
            <button className="button button--primary" onClick={() => onNavigate("dashboard")}>
              <Activity aria-hidden="true" />
              {usesDemoData ? "Look at example comparisons" : "Open the dashboard"}
            </button>
            <a
              className="button button--secondary"
              href="https://github.com/moritzbrantner/moonlight"
            >
              <GitBranch aria-hidden="true" />
              Repository
            </a>
          </div>
        </div>

        <figure className="hero-example">
          <figcaption>One comparison, three answers</figcaption>
          <dl>
            <div>
              <dt>Reference</dt>
              <dd>
                <code>{'{ "total": 42, "server": "a" }'}</code>
              </dd>
            </div>
            <div>
              <dt>Second reference</dt>
              <dd>
                <code>
                  {'{ "total": 42, "server": '}
                  <mark className="noise">"b"</mark>
                  {" }"}
                </code>
              </dd>
            </div>
            <div>
              <dt>Candidate</dt>
              <dd>
                <code>
                  {'{ "total": '}
                  <mark className="real">99</mark>
                  {', "server": "a" }'}
                </code>
              </dd>
            </div>
          </dl>
          <p>
            <strong>total</strong> is a real difference: both references say 42.{" "}
            <strong>server</strong> is noise: the references disagree with each other.
          </p>
        </figure>
      </section>

      <section className="section" id="verdicts">
        <h2>What the verdicts mean</h2>
        <p className="copy">
          The reference is the version you trust and the candidate is the new one. The second
          reference is the trusted version asked again. It is optional and shows which values are
          unstable.
        </p>
        <ul className="verdict-list">
          {VERDICTS.map((verdict) => (
            <li key={verdict}>
              <VerdictPill verdict={verdict} />
              <span>{VERDICT_TEXT[verdict].meaning}</span>
              <span>
                In reports: <code>{verdict}</code>
              </span>
            </li>
          ))}
        </ul>
      </section>

      <section className="section" id="use">
        <h2>Use it on your own project</h2>
        <ol className="use-steps">
          <li>
            <h3>Install the command</h3>
            <CopyBlock label="Install" text="cargo install moonlight-cli --locked" />
            <p>
              Or download a binary for Linux, macOS or Windows from the{" "}
              <a href="https://github.com/moritzbrantner/moonlight/releases">releases</a>.
            </p>
          </li>
          <li>
            <h3>Compare two commands</h3>
            <CopyBlock label="Compare" text={COMPARE_COMMAND} />
            <p>This one reports a real difference, because 42 became 43.</p>
          </li>
          <li>
            <h3>Check a branch of your project</h3>
            <CopyBlock label="Check a branch" text="moonlight eval run --candidate-ref my-branch" />
            <p>
              Runs your tests on the old and the new code. List the checks in{" "}
              <code>moonlight.eval.toml</code> first.
            </p>
          </li>
        </ol>
        <p className="copy">
          To compare two running HTTP services, put the Moonlight proxy in front of them. It sends
          every request to both, so only use it where repeating a request does no harm. The{" "}
          <a href="https://github.com/moritzbrantner/moonlight/blob/main/docs/moonlight/README.md">
            guide
          </a>{" "}
          covers all three ways.
        </p>
      </section>

      <section className="section" id="repository">
        <h2>What is in the repository</h2>
        <ul className="feature-list">
          <li>
            <strong>moonlight</strong>
            <span>The command line tool: compares commands, test suites and branches.</span>
          </li>
          <li>
            <strong>moonlight-http</strong>
            <span>The proxy: copies HTTP requests to the reference and the candidate.</span>
          </li>
          <li>
            <strong>moonlight-ui</strong>
            <span>This dashboard, for reading recorded comparisons.</span>
          </li>
          <li>
            <strong>moonlight-core</strong>
            <span>The shared part that compares answers, sorts differences and stores them.</span>
          </li>
        </ul>
      </section>

      <section className="section section--benchmarks" id="benchmarks">
        <h2>How fast it is</h2>
        <p className="copy">
          Times are in milliseconds, and lower is better. p50 is the middle value. p95 means 95 of
          100 measurements were at least this fast.
        </p>
        <ul className="signal-board__stats" aria-label="Latest benchmark summary">
          <li className="signal-board__stat">
            <span className="signal-board__stat-value">
              {formatNumber(httpBenchmark.targets.moonlight.requests_per_second, 0)}
            </span>
            <span className="signal-board__stat-description">
              requests per second through the proxy
            </span>
          </li>
          <li className="signal-board__stat">
            <span className="signal-board__stat-value">
              {formatMs(httpBenchmark.targets.moonlight.latency_ms.p95)} ms
            </span>
            <span className="signal-board__stat-description">per proxied request (p95)</span>
          </li>
          <li className="signal-board__stat">
            <span className="signal-board__stat-value">
              {formatMs(preferredCli.comparison.case_latency_ms.p95)} ms
            </span>
            <span className="signal-board__stat-description">per compared command (p95)</span>
          </li>
        </ul>

        <BenchmarkSection
          title="HTTP proxy, next to Diffy"
          generatedAt={httpBenchmark.generated_at}
          details={`${httpBenchmark.config.requests} requests per tool, ${httpBenchmark.config.concurrency} at a time, ${httpBenchmark.config.endpoints.length} endpoints. Diffy is another comparison proxy, run as two copies.`}
        >
          <div
            className="table-scroll"
            role="region"
            aria-label="HTTP proxy measurements"
            tabIndex={0}
          >
            <table>
              <thead>
                <tr>
                  <th>Tool</th>
                  <th>Requests</th>
                  <th>Succeeded</th>
                  <th>Errors</th>
                  <th>Requests/s</th>
                  <th>p50 ms</th>
                  <th>p95 ms</th>
                  <th>p99 ms</th>
                  <th>Mean ms</th>
                  <th>Slowest ms</th>
                </tr>
              </thead>
              <tbody>
                {httpTargets.map((target) => (
                  <HttpBenchmarkRow key={target.name} target={target} />
                ))}
              </tbody>
            </table>
          </div>
          <div className="validity-strip">
            <span>Same answer as Diffy:</span>
            {httpBenchmark.validity.map((entry) => (
              <span
                key={entry.endpoint}
                className={`validity ${entry.match ? "match" : "target_error"}`}
              >
                {entry.endpoint}: {entry.match ? "yes" : `${entry.mismatches.length} mismatches`}
              </span>
            ))}
          </div>
        </BenchmarkSection>

        <BenchmarkSection
          title="Command line tool"
          generatedAt={cliBenchmark.generated_at}
          details={`${cliBenchmark.config.comparison_runs} runs with ${cliBenchmark.config.comparison_cases} comparisons each. ${usingPublishedCliEvidence ? "Measured on the main branch" : "Measurement stored in the repository"}, ${cliBenchmark.environment.rustc}.`}
        >
          {argvP95Reduction != null && argvP95 != null && shellP95 != null ? (
            <div className="fast-path-summary" aria-label="Direct argv performance summary">
              <strong>Give commands as a list of arguments (argv).</strong>
              <span>
                That took {formatMs(argvP95)} ms per comparison (p95). Going through a shell took{" "}
                {formatMs(shellP95)} ms, so argv saved {formatNumber(argvP95Reduction, 1)}% of the
                time.
              </span>
            </div>
          ) : null}
          <CliPerformanceHistory history={cliHistory} />
          <div
            className="table-scroll"
            role="region"
            aria-label="Command line measurements"
            tabIndex={0}
          >
            <table>
              <thead>
                <tr>
                  <th>Tool</th>
                  <th>Status</th>
                  <th>Suite runs</th>
                  <th>Cases/run</th>
                  <th>Targets/case</th>
                  <th>Total cases</th>
                  <th>Total target runs</th>
                  <th>Suite p50 ms</th>
                  <th>Suite p95 ms</th>
                  <th>Per-case p50 ms</th>
                  <th>Per-case p95 ms</th>
                  <th>Per-target p50 ms</th>
                  <th>Per-target p95 ms</th>
                  <th>Version</th>
                </tr>
              </thead>
              <tbody>
                {measuredCliTools.map(([name, comparison]) => (
                  <CliBenchmarkRow key={name} name={name} comparison={comparison} />
                ))}
              </tbody>
            </table>
          </div>
          {skippedCliTools.length > 0 && (
            <details className="skipped-tools">
              <summary>Not measured: {countOf(skippedCliTools.length, "other tool")}</summary>
              <ul>
                {skippedCliTools.map(([name, comparison]) => (
                  <li key={name}>
                    <strong>{name}</strong> <span>{comparison.reason ?? comparison.status}</span>
                  </li>
                ))}
              </ul>
            </details>
          )}
          <details className="skipped-tools">
            <summary>
              Correctness checks: {countOf(Object.keys(cliBenchmark.scenarios).length, "scenario")}
            </summary>
            <ul>
              {Object.entries(cliBenchmark.scenarios).map(([scenario, result]) => (
                <li key={scenario}>
                  <strong>{scenario}</strong>{" "}
                  <span>
                    {result.validation_errors.length === 0
                      ? "passed"
                      : countOf(result.validation_errors.length, "problem")}
                    {", "}
                    {Object.entries(result.classifications)
                      .map(([verdict, count]) => `${count} × ${verdictLabel(verdict)}`)
                      .join(", ")}
                  </span>
                </li>
              ))}
            </ul>
          </details>
        </BenchmarkSection>
      </section>
    </div>
  );
}
