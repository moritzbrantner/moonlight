import { useEffect, useMemo, useRef, useState } from "react";
import { api, usesDemoData, type RunFilters } from "./api";
import { DashboardPage } from "./components/DashboardPage";
import { OverviewPage } from "./components/OverviewPage";
import type { ReviewChange } from "./components/ReviewPanel";
import { Topbar } from "./components/Topbar";
import { currentView, writeView, type Page, type View } from "./navigation";
import type {
  AppConfig,
  ComparisonRun,
  ComparisonRunListItem,
  RunReviewState,
  StatsSummary
} from "./types";
import { runTitle } from "./utils/run";

const PAGE_SIZE = 25;
/** The most rows the API returns at once. */
const MAX_ROWS = 1000;

function titleOf(view: View, opened: ComparisonRunListItem | ComparisonRun | null) {
  if (view.page === "overview") return "How Moonlight works";
  if (view.run && opened) return `${runTitle(opened.input)} · Moonlight`;
  return usesDemoData ? "Moonlight: compare a new version with the old one" : "Moonlight dashboard";
}

export function App() {
  const [view, setView] = useState(currentView);
  const { page, filters } = view;
  const [stats, setStats] = useState<StatsSummary | null>(null);
  const [runs, setRuns] = useState<ComparisonRunListItem[]>([]);
  const [runTotal, setRunTotal] = useState(0);
  const [nextRunOffset, setNextRunOffset] = useState<number | null>(null);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [firstId, setFirstId] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<ComparisonRun | null>(null);
  const [review, setReview] = useState<RunReviewState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [runError, setRunError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  // Answers can arrive after the filters changed; these two let a late answer be dropped and keep
  // a refresh from shortening a list the visitor has extended.
  const wantedFilters = useRef(filters);
  const shownFilters = useRef<RunFilters | null>(null);
  const rowCount = useRef(PAGE_SIZE);

  const selectedId = view.run ?? firstId;
  const selected = loaded?.id === selectedId ? loaded : null;
  const selectedFromList = useMemo(
    () => runs.find((run) => run.id === selectedId) ?? null,
    [runs, selectedId]
  );

  function go(next: View, mode: "push" | "replace" = "push") {
    writeView(next, mode);
    setView(next);
  }

  function showPage(nextPage: Page) {
    if (nextPage === "dashboard" || page !== nextPage) {
      go({ page: nextPage, run: null, filters: {} });
    }
    window.scrollTo?.({ top: 0, behavior: "instant" });
  }

  async function refresh() {
    try {
      const [nextStats, nextRunPage, nextConfig] = await Promise.all([
        api.stats(),
        api.runs({ ...filters, offset: 0, limit: rowCount.current }),
        api.config()
      ]);
      if (wantedFilters.current !== filters) return;
      const pageItems = Array.isArray(nextRunPage) ? nextRunPage : nextRunPage.items;
      setStats(nextStats);
      setRuns(pageItems);
      setRunTotal(Array.isArray(nextRunPage) ? pageItems.length : nextRunPage.total);
      setNextRunOffset(Array.isArray(nextRunPage) ? null : nextRunPage.next_offset);
      setConfig(nextConfig);
      // New comparisons arrive at the top; keep showing the one the visitor is reading.
      const filtersChanged = shownFilters.current !== filters;
      shownFilters.current = filters;
      setFirstId((current) => (current && !filtersChanged ? current : (pageItems[0]?.id ?? null)));
      setError(null);
    } catch (err) {
      if (wantedFilters.current !== filters) return;
      setError(err instanceof Error ? err.message : "Unknown error");
    }
    setLoading(false);
  }

  useEffect(() => {
    const handlePopState = () => setView(currentView());
    window.addEventListener("popstate", handlePopState);
    return () => window.removeEventListener("popstate", handlePopState);
  }, []);

  useEffect(() => {
    wantedFilters.current = filters;
    rowCount.current = PAGE_SIZE;
    if (page !== "dashboard") return;
    void refresh();
    if (usesDemoData) return;
    const timer = window.setInterval(() => void refresh(), 3500);
    return () => window.clearInterval(timer);
  }, [page, filters]);

  useEffect(() => {
    setReview(null);
    setRunError(null);
    if (!selectedId) return;
    let active = true;
    Promise.all([
      api.run(selectedId),
      api.review?.(selectedId) ??
        Promise.resolve({
          run_id: selectedId,
          status: "new" as const,
          note: null,
          tags: [],
          updated_at: new Date().toISOString()
        })
    ])
      .then(([nextRun, nextReview]) => {
        if (!active) return;
        setLoaded(nextRun);
        setReview(nextReview);
      })
      .catch((err: unknown) => {
        if (!active) return;
        const reason = err instanceof Error ? err.message : "Unknown error";
        setRunError(`This comparison could not be opened. ${reason}.`);
      });
    return () => {
      active = false;
    };
  }, [selectedId]);

  const title = titleOf(view, selected ?? selectedFromList);
  useEffect(() => {
    document.title = title;
  }, [title]);

  async function loadMoreRuns() {
    if (nextRunOffset === null) return;
    try {
      const nextPage = await api.runs({ ...filters, offset: nextRunOffset, limit: PAGE_SIZE });
      if (wantedFilters.current !== filters) return;
      const pageItems = Array.isArray(nextPage) ? nextPage : nextPage.items;
      rowCount.current = Math.min(nextRunOffset + pageItems.length, MAX_ROWS);
      setRuns((current) => {
        const known = new Set(current.map((run) => run.id));
        return [...current, ...pageItems.filter((run) => !known.has(run.id))];
      });
      setRunTotal(Array.isArray(nextPage) ? pageItems.length : nextPage.total);
      setNextRunOffset(Array.isArray(nextPage) ? null : nextPage.next_offset);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unknown error");
    }
  }

  async function updateReview(update: ReviewChange) {
    if (!selectedId) return;
    // Show the change at once, so typing a note does not wait for the server.
    setReview({
      run_id: selectedId,
      status: update.status,
      note: update.note ?? null,
      tags: update.tags ?? [],
      updated_at: new Date().toISOString()
    });
    try {
      await api.updateReview?.(selectedId, update);
      setRunError(null);
    } catch (err) {
      const reason = err instanceof Error ? err.message : "Unknown error";
      setRunError(`Your review was not saved. ${reason}.`);
    }
  }

  return (
    <>
      <Topbar page={page} onNavigate={showPage} onRefresh={usesDemoData ? undefined : refresh} />
      <main className="app-shell">
        {page === "overview" ? (
          <OverviewPage onNavigate={showPage} />
        ) : (
          <DashboardPage
            config={config}
            error={error}
            runError={runError}
            loading={loading}
            filters={filters}
            openId={view.run}
            onCloseRun={() => go({ ...view, run: null })}
            onSelectRun={(run) => go({ ...view, run })}
            onFiltersChange={(nextFilters, typing) =>
              go({ page, run: null, filters: nextFilters }, typing ? "replace" : "push")
            }
            onLoadMoreRuns={loadMoreRuns}
            onRetry={() => void refresh()}
            onShowOverview={() => showPage("overview")}
            onUpdateReview={updateReview}
            review={review}
            runs={runs}
            runTotal={runTotal}
            selected={selected}
            selectedFromList={selectedFromList}
            selectedId={selectedId}
            stats={stats}
          />
        )}
      </main>
    </>
  );
}
