import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { describe, expect, it, vi } from "vitest";
import { configFixture, runFixture, runListFixture, statsFixture } from "../test/fixtures";

vi.mock("../api", () => ({ usesDemoData: true }));

import { DashboardPage } from "./DashboardPage";

function renderPage(props: Partial<ComponentProps<typeof DashboardPage>> = {}) {
  return render(
    <DashboardPage
      config={configFixture}
      error={null}
      loading={false}
      onSelectRun={vi.fn()}
      runs={runListFixture}
      selected={runFixture}
      selectedFromList={runListFixture[0]}
      selectedId={runFixture.id}
      stats={statsFixture}
      {...props}
    />
  );
}

const nothingLoaded = {
  config: null,
  runs: [],
  selected: null,
  selectedFromList: null,
  selectedId: null,
  stats: null
};

describe("DashboardPage", () => {
  it("explains the example page and leads with the number of real differences", () => {
    renderPage();

    expect(screen.getByText("This page shows made-up example data.")).toBeInTheDocument();
    expect(
      screen.getByRole("heading", {
        name: "3 of 6 comparisons show a real difference. 1 could not be compared."
      })
    ).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Comparisons" })).toBeInTheDocument();
    expect(screen.getByText("Proxy settings")).toBeInTheDocument();
    expect(screen.getAllByText("GET /regression").length).toBeGreaterThan(0);
  });

  it("filters the list from a counter and clears the filter with the same counter", async () => {
    const user = userEvent.setup();
    const onFiltersChange = vi.fn();
    const { rerender } = renderPage({ onFiltersChange });

    await user.click(screen.getByRole("button", { name: /^Only noise/ }));
    expect(onFiltersChange).toHaveBeenLastCalledWith({ classification: "reference_noise" });

    rerender(
      <DashboardPage
        {...nothingLoaded}
        error={null}
        loading={false}
        onSelectRun={vi.fn()}
        stats={statsFixture}
        filters={{ classification: "reference_noise" }}
        onFiltersChange={onFiltersChange}
      />
    );
    await user.click(screen.getByRole("button", { name: /^Only noise/ }));
    expect(onFiltersChange).toHaveBeenLastCalledWith({ classification: "" });
  });

  it("says that comparisons are loading instead of showing zeros", () => {
    renderPage({ ...nothingLoaded, loading: true });

    expect(screen.getByText("Loading comparisons…")).toBeInTheDocument();
    expect(screen.queryByText("No comparisons recorded yet.")).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Summary" })).not.toBeInTheDocument();
  });

  it("shows a load error with a way to try again", async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn();
    renderPage({ ...nothingLoaded, error: "API failed", onRetry });

    expect(screen.getByRole("alert")).toHaveTextContent("API failed");
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(onRetry).toHaveBeenCalled();
  });

  it("shows empty list and detail states", () => {
    renderPage(nothingLoaded);

    expect(screen.getByText(/No comparisons recorded yet/)).toBeInTheDocument();
    expect(
      screen.getByText("Choose a comparison to see both answers side by side.")
    ).toBeInTheDocument();
  });
});
