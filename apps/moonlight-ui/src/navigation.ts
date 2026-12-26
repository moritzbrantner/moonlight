import type { RunFilters } from "./api";
import type { Adapter } from "./types";
import { VERDICTS } from "./utils/verdict";

export type Page = "overview" | "dashboard";

/** Everything the address bar holds: the page, the opened comparison and the list filters. */
export type View = {
  page: Page;
  run: string | null;
  filters: RunFilters;
};

const ADAPTERS: Adapter[] = ["http", "cli", "project"];
const PARAMS = ["page", "run", "verdict", "adapter", "q", "status"];

export function currentView(): View {
  const params = new URLSearchParams(window.location.search);
  return {
    page: params.get("page") === "overview" ? "overview" : "dashboard",
    run: params.get("run") || null,
    filters: {
      classification: VERDICTS.find((verdict) => verdict === params.get("verdict")) ?? "",
      adapter: ADAPTERS.find((adapter) => adapter === params.get("adapter")) ?? "",
      q: params.get("q") ?? "",
      status: params.get("status")?.replace(/\D/g, "") ?? ""
    }
  };
}

export function writeView(view: View, mode: "push" | "replace") {
  const url = new URL(window.location.href);
  for (const name of PARAMS) url.searchParams.delete(name);
  if (view.page === "overview") {
    url.searchParams.set("page", "overview");
  } else {
    if (view.run) url.searchParams.set("run", view.run);
    if (view.filters.classification) url.searchParams.set("verdict", view.filters.classification);
    if (view.filters.adapter) url.searchParams.set("adapter", view.filters.adapter);
    if (view.filters.q?.trim()) url.searchParams.set("q", view.filters.q);
    if (view.filters.status) url.searchParams.set("status", view.filters.status);
  }
  url.hash = "";
  window.history[mode === "push" ? "pushState" : "replaceState"]({}, "", url);
}
