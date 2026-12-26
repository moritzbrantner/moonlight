import { RefreshCw } from "lucide-react";
import type { Page } from "../navigation";

type TopbarProps = {
  page: Page;
  onNavigate: (page: Page) => void;
  /** Left out when there is no live data to load again. */
  onRefresh?: () => Promise<void>;
};

const PAGES: { page: Page; label: string }[] = [
  { page: "overview", label: "Overview" },
  { page: "dashboard", label: "Dashboard" }
];

export function Topbar({ page, onNavigate, onRefresh }: TopbarProps) {
  return (
    <header className="topbar">
      <button
        className="brand"
        onClick={() => onNavigate("overview")}
        aria-label="Moonlight overview"
      >
        <span className="brand__mark" aria-hidden="true">
          ML
        </span>
        <span>Moonlight</span>
      </button>
      <nav className="top-actions" aria-label="Pages">
        {PAGES.map((item) => (
          <button
            key={item.page}
            className={`nav-button ${page === item.page ? "active" : ""}`}
            onClick={() => onNavigate(item.page)}
            aria-current={page === item.page ? "page" : undefined}
          >
            {item.label}
          </button>
        ))}
        {page === "dashboard" && onRefresh && (
          <button
            className="icon-button"
            onClick={() => void onRefresh()}
            title="Refresh data"
            aria-label="Refresh data"
          >
            <RefreshCw size={18} />
          </button>
        )}
      </nav>
    </header>
  );
}
