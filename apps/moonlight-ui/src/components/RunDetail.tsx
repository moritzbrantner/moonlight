import { ArrowLeft } from "lucide-react";
import type { Ref } from "react";
import { api, usesDemoData } from "../api";
import type { ComparisonRun, ComparisonRunListItem, RunReviewState } from "../types";
import { formatDuration } from "../utils/format";
import { ADAPTER_LABEL, differencesOf, runTitle, verdictSentence } from "../utils/run";
import { DiffViewer } from "./DiffViewer";
import { ReviewPanel, type ReviewChange } from "./ReviewPanel";
import { RunInputPanel } from "./RunInputPanel";
import { TargetCard } from "./TargetCard";
import { VerdictPill } from "./VerdictPill";

type RunDetailProps = {
  run: ComparisonRun | null;
  fallback: ComparisonRunListItem | null;
  review?: RunReviewState | null;
  error?: string | null;
  headingRef?: Ref<HTMLHeadingElement>;
  onClose?: () => void;
  onUpdateReview?: (update: ReviewChange) => void;
};

function timeNote(run: ComparisonRun) {
  if (run.primary.error || run.candidate.error) return null;
  const difference = run.candidate.latency_ms - run.primary.latency_ms;
  return difference === 0
    ? "same as the reference"
    : `${formatDuration(Math.abs(difference))} ${difference > 0 ? "slower" : "faster"}`;
}

export function RunDetail({
  run,
  fallback,
  review = null,
  error = null,
  headingRef,
  onClose,
  onUpdateReview = () => {}
}: RunDetailProps) {
  const back = onClose && (
    <button className="back-button" onClick={onClose}>
      <ArrowLeft size={18} aria-hidden="true" />
      All comparisons
    </button>
  );

  if (!run) {
    return (
      <section className="detail-panel" aria-label="Opened comparison">
        {back}
        <div className="detail-title">
          {/* Same place and key as below, so focus stays here when the comparison arrives. */}
          <div>
            <h2 key="title" ref={headingRef} tabIndex={-1}>
              {fallback ? runTitle(fallback.input) : "No comparison open"}
            </h2>
          </div>
        </div>
        <p className="empty">
          {error ??
            (fallback
              ? "Loading this comparison…"
              : "Choose a comparison to see both answers side by side.")}
        </p>
      </section>
    );
  }

  const { primary, candidate, secondary, adapter, comparison } = run;
  const differences = differencesOf(run);
  const candidateDifferences = differences.filter(
    (difference) => difference.candidate !== difference.primary
  );
  const secondaryDifferences = differences
    .filter((difference) => difference.secondary !== difference.primary)
    .map((difference) => ({ ...difference, verdict: "noise" as const }));

  return (
    <section className="detail-panel" aria-label="Opened comparison">
      {back}
      <div className="detail-title">
        <div>
          <span className="method">{ADAPTER_LABEL[adapter]}</span>
          <h2 key="title" ref={headingRef} tabIndex={-1}>
            {runTitle(run.input)}
          </h2>
          <time dateTime={run.timestamp}>{new Date(run.timestamp).toLocaleString()}</time>
        </div>
        <VerdictPill verdict={comparison.classification} />
      </div>
      <p className={`verdict-sentence ${comparison.classification}`}>{verdictSentence(run)}</p>

      <DiffViewer differences={differences} hasSecondary={secondary !== null} />

      <section className="answers">
        <div className="section-heading">
          <h3>Answers side by side</h3>
          {differences.some(({ verdict }) => verdict !== "failed") && (
            <span>
              <b aria-hidden="true">≠</b> real difference, <b aria-hidden="true">~</b> noise
            </span>
          )}
        </div>
        <div className="target-grid">
          <TargetCard
            title="Reference"
            role="The version you trust"
            adapter={adapter}
            target={primary}
            other={candidateDifferences.length > 0 ? candidate : secondary}
            differences={differences}
          />
          <TargetCard
            title="Candidate"
            role="The new version"
            adapter={adapter}
            target={candidate}
            other={primary}
            differences={candidateDifferences}
            timeNote={timeNote(run)}
          />
        </div>
        {secondary && (
          <details className="second-reference">
            <summary>Second reference, used to spot noise</summary>
            <TargetCard
              title="Second reference"
              role="The trusted version, asked a second time"
              adapter={adapter}
              target={secondary}
              other={primary}
              differences={secondaryDifferences}
            />
          </details>
        )}
      </section>

      <RunInputPanel run={run} />

      <ReviewPanel
        review={review}
        error={error}
        noise={comparison.reference_noise}
        saved={!usesDemoData}
        onUpdateReview={onUpdateReview}
      />
      {!usesDemoData && (
        <p className="report-links">
          Report:{" "}
          <a href={api.reportUrl(run.id, "markdown")} target="_blank" rel="noreferrer">
            Markdown
          </a>{" "}
          <a href={api.reportUrl(run.id, "json")} target="_blank" rel="noreferrer">
            JSON
          </a>
        </p>
      )}
    </section>
  );
}
