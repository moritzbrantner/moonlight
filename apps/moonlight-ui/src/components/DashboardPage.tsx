import { useEffect, useRef } from "react";
import type { RunFilters } from "../api";
import { usesDemoData } from "../api";
import type {
  AppConfig,
  ComparisonRun,
  ComparisonRunListItem,
  RunReviewState,
  StatsSummary
} from "../types";
import { ConfigPanel } from "./ConfigPanel";
import { DemoIntro } from "./DemoIntro";
import type { ReviewChange } from "./ReviewPanel";
import { RunDetail } from "./RunDetail";
import { RunList, runRowId } from "./RunList";
import { Summary } from "./Summary";

/** Below this width the list and the opened comparison take turns. Same value in responsive.css. */
const NARROW = "(max-width: 1100px)";

type DashboardPageProps = {
  config: AppConfig | null;
  error: string | null;
  runError?: string | null;
  loading: boolean;
  filters?: RunFilters;
  /** The comparison the visitor opened, as opposed to the one shown by default. */
  openId?: string | null;
  onCloseRun?: () => void;
  onFiltersChange?: (filters: RunFilters, typing?: boolean) => void;
  onLoadMoreRuns?: () => void;
  onRetry?: () => void;
  onSelectRun: (id: string) => void;
  onShowOverview?: () => void;
  onUpdateReview?: (update: ReviewChange) => void;
  review?: RunReviewState | null;
  runs: ComparisonRunListItem[];
  runTotal?: number;
  selected: ComparisonRun | null;
  selectedFromList: ComparisonRunListItem | null;
  selectedId: string | null;
  stats: StatsSummary | null;
};

export function DashboardPage({
  config,
  error,
  runError = null,
  loading,
  filters = {},
  openId = null,
  onCloseRun = () => {},
  onFiltersChange = () => {},
  onLoadMoreRuns = () => {},
  onRetry = () => {},
  onSelectRun,
  onShowOverview = () => {},
  onUpdateReview = () => {},
  review = null,
  runs,
  runTotal = runs.length,
  selected,
  selectedFromList,
  selectedId,
  stats
}: DashboardPageProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  const shownId = useRef(openId);

  // On a narrow screen the list and the comparison replace each other, so focus has to follow.
  useEffect(() => {
    const previous = shownId.current;
    shownId.current = openId;
    if (previous === openId || !window.matchMedia?.(NARROW).matches) return;
    if (openId) {
      window.scrollTo({ top: 0, behavior: "instant" });
      heading.current?.focus({ preventScroll: true });
    } else if (previous) {
      document.getElementById(runRowId(previous))?.focus();
    }
  }, [openId]);

  return (
    <div className={`dashboard-page ${openId ? "dashboard-page--open" : ""}`}>
      {usesDemoData ? (
        <>
          <h1 className="sr-only open-title">Moonlight example comparison</h1>
          <DemoIntro onShowOverview={onShowOverview} />
        </>
      ) : (
        <h1 className="sr-only">Comparisons recorded by Moonlight</h1>
      )}
      {error && (
        <div className="banner" role="alert">
          <p>
            <strong>Comparisons could not be loaded.</strong> {error}. Check that the Moonlight
            proxy is running.
          </p>
          <button className="small-button" onClick={onRetry}>
            Try again
          </button>
        </div>
      )}

      {stats && stats.total_runs > 0 && (
        <Summary
          stats={stats}
          verdict={filters.classification ?? ""}
          onVerdictChange={(classification) => onFiltersChange({ ...filters, classification })}
        />
      )}

      {(loading || !error || runs.length > 0) && (
        <div className="workspace">
          <RunList
            runs={runs}
            runTotal={runTotal}
            typeCounts={stats?.adapters}
            selectedId={selectedId}
            filters={filters}
            loading={loading}
            onFiltersChange={onFiltersChange}
            onLoadMore={onLoadMoreRuns}
            onSelect={onSelectRun}
          />
          <RunDetail
            run={selected}
            fallback={selectedFromList}
            review={review}
            error={runError}
            headingRef={heading}
            onClose={onCloseRun}
            onUpdateReview={onUpdateReview}
          />
        </div>
      )}
      {config && <ConfigPanel config={config} />}
    </div>
  );
}
