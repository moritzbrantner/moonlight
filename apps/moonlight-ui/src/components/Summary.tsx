import { Layers } from "lucide-react";
import type { Classification, StatsSummary } from "../types";
import { formatDuration, formatNumber } from "../utils/format";
import { VERDICTS, VERDICT_TEXT } from "../utils/verdict";
import { Metric } from "./Metric";
import { VerdictIcon } from "./VerdictPill";

type SummaryProps = {
  stats: StatsSummary;
  verdict: Classification | "";
  onVerdictChange: (verdict: Classification | "") => void;
};

function headline(stats: StatsSummary) {
  const real = stats.suspicious_differences + stats.suspicious_with_noise;
  const total = formatNumber(stats.total_runs);
  const comparisons = stats.total_runs === 1 ? "comparison" : "comparisons";
  const found =
    real === 0
      ? `No real difference in ${total} ${comparisons}.`
      : `${formatNumber(real)} of ${total} ${comparisons} ${real === 1 ? "shows" : "show"} a real difference.`;
  return stats.target_errors === 0
    ? found
    : `${found} ${formatNumber(stats.target_errors)} could not be compared.`;
}

export function Summary({ stats, verdict, onVerdictChange }: SummaryProps) {
  const counts: Record<Classification, number> = {
    match: stats.matches,
    suspicious_difference: stats.suspicious_differences,
    suspicious_with_noise: stats.suspicious_with_noise,
    reference_noise: stats.reference_noise,
    target_error: stats.target_errors
  };
  const { primary_avg_ms, candidate_avg_ms, secondary_avg_ms } = stats.latency;

  return (
    <section className="summary" aria-label="Summary">
      <h2>{headline(stats)}</h2>
      <div className="metrics" role="group" aria-label="Show comparisons by verdict">
        <Metric
          label="All"
          hint="Every comparison"
          value={formatNumber(stats.total_runs)}
          icon={<Layers size={16} aria-hidden="true" />}
          selected={verdict === ""}
          onSelect={() => onVerdictChange("")}
        />
        {VERDICTS.map((option) => (
          <Metric
            key={option}
            label={VERDICT_TEXT[option].label}
            hint={VERDICT_TEXT[option].hint}
            value={formatNumber(counts[option])}
            icon={<VerdictIcon verdict={option} size={16} />}
            tone={option}
            selected={verdict === option}
            onSelect={() => onVerdictChange(verdict === option ? "" : option)}
          />
        ))}
      </div>
      <p className="summary__times">
        Average answer time: reference {formatDuration(primary_avg_ms)}, candidate{" "}
        {formatDuration(candidate_avg_ms)}
        {secondary_avg_ms !== null && `, second reference ${formatDuration(secondary_avg_ms)}`}.
        {stats.target_errors > 0 && " Timeouts count with the time spent waiting."}
      </p>
    </section>
  );
}
