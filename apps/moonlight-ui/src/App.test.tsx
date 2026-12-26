import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { demoRuns } from "./demoData";
import { configFixture, runListFixture, statsFixture } from "./test/fixtures";

const OVERVIEW_HEADING = "Check that a new version still answers like the old one.";

async function renderApp(url = "/", usesDemoData = true) {
  window.history.replaceState({}, "", url);
  const api = {
    config: vi.fn().mockResolvedValue(configFixture),
    runs: vi.fn().mockResolvedValue(runListFixture),
    run: vi.fn((id: string) => {
      const run = demoRuns.find((candidate) => candidate.id === id);
      return run ? Promise.resolve(run) : Promise.reject(new Error("Not found"));
    }),
    stats: vi.fn().mockResolvedValue(statsFixture),
    reportUrl: () => "/report"
  };
  vi.doMock("./api", () => ({ api, usesDemoData }));
  const { App } = await import("./App");
  render(<App />);
  return api;
}

describe("App", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllTimers();
    vi.resetModules();
    vi.restoreAllMocks();
  });

  it("defaults to the dashboard without an overview query param", async () => {
    await renderApp("/");

    expect(await screen.findByRole("heading", { name: "Comparisons" })).toBeInTheDocument();
    expect(await screen.findByText("This page shows made-up example data.")).toBeInTheDocument();
  });

  it("renders overview when URL has page=overview", async () => {
    await renderApp("/?page=overview");

    expect(screen.getByRole("heading", { name: OVERVIEW_HEADING })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Comparisons" })).not.toBeInTheDocument();
    expect(document.title).toBe("How Moonlight works");
  });

  it("updates page and URL when navigating", async () => {
    const user = userEvent.setup();
    await renderApp("/");

    await user.click(screen.getByRole("button", { name: "Overview" }));
    expect(screen.getByRole("heading", { name: OVERVIEW_HEADING })).toBeInTheDocument();
    expect(window.location.search).toBe("?page=overview");

    await user.click(screen.getByRole("button", { name: "Dashboard" }));
    expect(await screen.findByRole("heading", { name: "Comparisons" })).toBeInTheDocument();
    expect(window.location.search).toBe("");
  });

  it("keeps the opened comparison and the filters in the URL", async () => {
    const user = userEvent.setup();
    const api = await renderApp("/?verdict=reference_noise&q=noise");

    await waitFor(() =>
      expect(api.runs).toHaveBeenLastCalledWith(
        expect.objectContaining({ classification: "reference_noise", q: "noise" })
      )
    );
    await user.click(await screen.findByRole("button", { name: /GET \/noise\?/ }));
    expect(window.location.search).toBe("?run=demo-noise&verdict=reference_noise&q=noise");
    await waitFor(() => expect(document.title).toBe("GET /noise?demo=true · Moonlight"));

    await user.click(screen.getByRole("button", { name: "All comparisons" }));
    expect(window.location.search).toBe("?verdict=reference_noise&q=noise");
  });

  it("says when a linked comparison does not exist", async () => {
    await renderApp("/?run=gone");

    expect(
      await screen.findByText("This comparison could not be opened. Not found.")
    ).toBeInTheDocument();
  });

  it("refreshes live data on request", async () => {
    const user = userEvent.setup();
    const api = await renderApp("/", false);

    expect((await screen.findAllByText("GET /regression")).length).toBeGreaterThan(0);
    expect(api.stats).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Refresh data" }));
    await waitFor(() => expect(api.stats).toHaveBeenCalledTimes(2));
  });

  it("offers no refresh for the fixed example data", async () => {
    await renderApp("/");

    expect((await screen.findAllByText("GET /regression")).length).toBeGreaterThan(0);
    expect(screen.queryByRole("button", { name: "Refresh data" })).not.toBeInTheDocument();
  });
});
