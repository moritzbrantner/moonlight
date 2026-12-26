import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { demoRuns } from "../demoData";
import { noiseRunFixture, runFixture, runListFixture } from "../test/fixtures";
import { RunDetail } from "./RunDetail";

describe("RunDetail", () => {
  it("shows placeholder when no run is selected", () => {
    render(<RunDetail run={null} fallback={null} />);

    expect(screen.getByRole("heading", { name: "No comparison open" })).toBeInTheDocument();
    expect(
      screen.getByText("Choose a comparison to see both answers side by side.")
    ).toBeInTheDocument();
  });

  it("uses fallback title without a full run", () => {
    render(<RunDetail run={null} fallback={runListFixture[0]} />);

    expect(screen.getByRole("heading", { name: "GET /regression" })).toBeInTheDocument();
  });

  it("shows both answers with the changed line marked, the times and the request", () => {
    render(<RunDetail run={runFixture} fallback={runListFixture[0]} />);

    expect(screen.getByRole("heading", { name: "GET /regression" })).toBeInTheDocument();
    expect(screen.getByText(new Date(runFixture.timestamp).toLocaleString())).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Reference" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Candidate" })).toBeInTheDocument();
    expect(screen.getByLabelText("Reference answer")).toHaveTextContent(
      'Real difference: "value": 42'
    );
    expect(screen.getByLabelText("Candidate answer")).toHaveTextContent(
      'Real difference: "value": 43'
    );
    expect(screen.getByLabelText("Second reference answer")).not.toHaveTextContent(
      "Real difference"
    );
    expect(screen.getByText("(6 ms slower)")).toBeInTheDocument();
    expect(screen.getByLabelText("Request")).toHaveTextContent("GET /regression");
  });

  it("leaves out the second reference when there was none", () => {
    const projectRun = demoRuns.find((run) => run.id === "demo-project")!;
    render(<RunDetail run={projectRun} fallback={null} />);

    expect(screen.queryByText("Second reference, used to spot noise")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Command run on every side")).toHaveTextContent("cargo test");
  });

  it("renders report links and review actions", async () => {
    const user = userEvent.setup();
    const onUpdateReview = vi.fn();
    render(
      <RunDetail
        run={noiseRunFixture}
        fallback={null}
        review={{
          run_id: noiseRunFixture.id,
          status: "accepted",
          note: null,
          tags: [],
          updated_at: noiseRunFixture.timestamp
        }}
        onUpdateReview={onUpdateReview}
      />
    );

    expect(screen.getByRole("link", { name: "Markdown" })).toHaveAttribute(
      "href",
      `/api/runs/${noiseRunFixture.id}/report?format=markdown`
    );
    expect(screen.getByRole("link", { name: "JSON" })).toHaveAttribute(
      "href",
      `/api/runs/${noiseRunFixture.id}/report?format=json`
    );
    const decision = within(screen.getByRole("group", { name: "Decision" }));
    expect(decision.getByRole("button", { name: "Accept" })).toHaveAttribute(
      "aria-pressed",
      "true"
    );
    await user.click(decision.getByRole("button", { name: "Ignore" }));
    expect(onUpdateReview).toHaveBeenCalledWith({ status: "ignored", note: null, tags: [] });
    await user.click(screen.getByRole("button", { name: "Add tag ignore:$.region" }));
    expect(onUpdateReview).toHaveBeenLastCalledWith({
      status: "accepted",
      note: null,
      tags: ["ignore:$.region"]
    });
  });
});
