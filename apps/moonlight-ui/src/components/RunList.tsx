import type { RunFilters } from "../api";
import type { AdapterCounts, ComparisonRunListItem } from "../types";
import { ADAPTER_LABEL, rowSummary, runTitle } from "../utils/run";
import { formatNumber } from "../utils/format";
import { VERDICTS, VERDICT_TEXT } from "../utils/verdict";
import { VerdictPill } from "./VerdictPill";

type RunListProps = {
  runs: ComparisonRunListItem[];
  runTotal?: number;
  /** Number of recorded comparisons per type, regardless of the filters. */
  typeCounts?: AdapterCounts;
  selectedId: string | null;
  filters?: RunFilters;
  loading?: boolean;
  /** `typing` is set while a text field changes, so the caller can skip a history entry. */
  onFiltersChange?: (filters: RunFilters, typing?: boolean) => void;
  onLoadMore?: () => void;
  onSelect: (id: string) => void;
};

const TYPES = [
  ["http", "HTTP requests"],
  ["cli", "Commands"],
  ["project", "Project checks"]
] as const;

export function runRowId(id: string) {
  return `run-row-${id}`;
}

export function RunList({
  runs,
  runTotal = runs.length,
  typeCounts,
  selectedId,
  filters = {},
  loading = false,
  onFiltersChange = () => {},
  onLoadMore = () => {},
  onSelect
}: RunListProps) {
  const filtered = Boolean(
    filters.classification || filters.adapter || filters.q?.trim() || filters.status
  );

  return (
    <section className="request-list" aria-label="Comparisons">
      <div className="section-heading">
        <h2>Comparisons</h2>
        <span role="status">
          {runs.length === runTotal ? `${runTotal} shown` : `${runs.length} of ${runTotal} shown`}
        </span>
      </div>
      <div className="run-filters">
        <input
          type="search"
          aria-label="Search comparisons"
          placeholder="Search path or command"
          value={filters.q ?? ""}
          onChange={(event) => onFiltersChange({ ...filters, q: event.target.value }, true)}
        />
        <select
          aria-label="Filter by verdict"
          value={filters.classification ?? ""}
          onChange={(event) =>
            onFiltersChange({
              ...filters,
              classification: event.target.value as RunFilters["classification"]
            })
          }
        >
          <option value="">All verdicts</option>
          {VERDICTS.map((verdict) => (
            <option key={verdict} value={verdict}>
              {VERDICT_TEXT[verdict].label}
            </option>
          ))}
        </select>
        <select
          aria-label="Filter by type"
          value={filters.adapter ?? ""}
          onChange={(event) =>
            onFiltersChange({ ...filters, adapter: event.target.value as RunFilters["adapter"] })
          }
        >
          <option value="">All types</option>
          {TYPES.map(([adapter, label]) => (
            <option key={adapter} value={adapter}>
              {typeCounts ? `${label} (${formatNumber(typeCounts[adapter])})` : label}
            </option>
          ))}
        </select>
        <input
          aria-label="Filter by status or exit code"
          inputMode="numeric"
          placeholder="Status or exit code"
          value={filters.status ?? ""}
          onChange={(event) =>
            onFiltersChange({ ...filters, status: event.target.value.replace(/\D/g, "") }, true)
          }
        />
      </div>
      <div className="list-scroll">
        {runs.length > 0 && (
          <ul>
            {runs.map((run) => (
              <li key={run.id}>
                <button
                  id={runRowId(run.id)}
                  className={`request-row ${run.id === selectedId ? "selected" : ""}`}
                  aria-current={run.id === selectedId ? "true" : undefined}
                  onClick={() => onSelect(run.id)}
                >
                  <span className="method">{ADAPTER_LABEL[run.adapter]}</span>
                  <span className="path">{runTitle(run.input)}</span>
                  <VerdictPill verdict={run.classification} />
                  <span className="status">{rowSummary(run)}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
        {runs.length === 0 && loading && <p className="empty">Loading comparisons…</p>}
        {runs.length === 0 && !loading && filtered && (
          <div className="empty">
            <p>No comparison matches these filters.</p>
            <button className="small-button" onClick={() => onFiltersChange({})}>
              Reset filters
            </button>
          </div>
        )}
        {runs.length === 0 && !loading && !filtered && (
          <div className="empty">
            <p>
              No comparisons recorded yet. Send a request through the Moonlight proxy and it appears
              here.
            </p>
            <a href="https://github.com/moritzbrantner/moonlight/blob/main/docs/moonlight/README.md#run-locally">
              How to run a comparison
            </a>
          </div>
        )}
        {runs.length < runTotal && (
          <button className="load-more" onClick={onLoadMore}>
            Load more
          </button>
        )}
      </div>
    </section>
  );
}
