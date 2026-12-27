import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { runListFixture } from "../test/fixtures";
import type { AdapterCounts } from "../types";
import { RunList } from "./RunList";

describe("RunList", () => {
  it("renders count, rows, verdicts, statuses in words, and selected state", () => {
    render(<RunList runs={runListFixture} selectedId={runListFixture[0].id} onSelect={vi.fn()} />);

    expect(screen.getByRole("heading", { name: "Comparisons" })).toBeInTheDocument();
    expect(screen.getByText(`${runListFixture.length} shown`)).toBeInTheDocument();
    const row = screen.getByRole("button", { name: /GET \/regression/i });
    expect(row).toHaveAttribute("aria-current", "true");
    expect(row).toHaveTextContent("Real difference");
    expect(row).toHaveTextContent("Both returned status 200, 1 real difference");
  });

  it("calls onSelect with selected run id", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<RunList runs={runListFixture} selectedId={null} onSelect={onSelect} />);

    await user.click(screen.getByRole("button", { name: /GET \/noise\?/i }));
    expect(onSelect).toHaveBeenCalledWith("demo-noise");
  });

  it("emits filter changes and load more requests", async () => {
    const user = userEvent.setup();
    const onFiltersChange = vi.fn();
    const onLoadMore = vi.fn();
    render(
      <RunList
        runs={runListFixture.slice(0, 1)}
        runTotal={runListFixture.length}
        selectedId={null}
        filters={{ q: "regressio" }}
        onFiltersChange={onFiltersChange}
        onLoadMore={onLoadMore}
        onSelect={vi.fn()}
      />
    );

    await user.type(screen.getByLabelText("Search comparisons"), "n");
    expect(onFiltersChange).toHaveBeenLastCalledWith({ q: "regression" }, true);
    await user.selectOptions(screen.getByLabelText("Filter by type"), "http");
    expect(onFiltersChange).toHaveBeenLastCalledWith({ q: "regressio", adapter: "http" });
    await user.click(screen.getByRole("button", { name: "Load more" }));
    expect(onLoadMore).toHaveBeenCalled();
  });

  it("shows how many comparisons each type filter lists", () => {
    const list = (typeCounts?: AdapterCounts) => (
      <RunList runs={runListFixture} selectedId={null} typeCounts={typeCounts} onSelect={vi.fn()} />
    );
    const { rerender } = render(list({ http: 1200, cli: 12, project: 0 }));

    expect(screen.getByRole("option", { name: "HTTP requests (1,200)" })).toHaveValue("http");
    expect(screen.getByRole("option", { name: "Commands (12)" })).toHaveValue("cli");
    expect(screen.getByRole("option", { name: "Project checks (0)" })).toHaveValue("project");

    rerender(list());
    expect(screen.getByRole("option", { name: "Commands" })).toBeInTheDocument();
  });

  it("shows empty state", () => {
    render(<RunList runs={[]} selectedId={null} onSelect={vi.fn()} />);

    expect(screen.getByText(/No comparisons recorded yet/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "How to run a comparison" })).toBeInTheDocument();
  });

  it("offers a reset when the filters hide everything", async () => {
    const user = userEvent.setup();
    const onFiltersChange = vi.fn();
    render(
      <RunList
        runs={[]}
        selectedId={null}
        filters={{ q: "nothing" }}
        onFiltersChange={onFiltersChange}
        onSelect={vi.fn()}
      />
    );

    await user.click(screen.getByRole("button", { name: "Reset filters" }));
    expect(onFiltersChange).toHaveBeenCalledWith({});
  });
});
