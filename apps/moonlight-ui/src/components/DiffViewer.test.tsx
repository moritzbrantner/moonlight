import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { demoRuns } from "../demoData";
import { runFixture } from "../test/fixtures";
import { differencesOf } from "../utils/run";
import { DiffViewer } from "./DiffViewer";

describe("DiffViewer", () => {
  it("renders count and empty state", () => {
    render(<DiffViewer differences={[]} hasSecondary />);

    expect(screen.getByRole("heading", { name: "What differs" })).toBeInTheDocument();
    expect(screen.getByText("0")).toBeInTheDocument();
    expect(screen.getByText("Nothing differs.")).toBeInTheDocument();
  });

  it("shows the value of every side and says why it is real or noise", () => {
    const noisyRun = demoRuns.find((run) => run.id === "demo-noisy-regression")!;
    render(<DiffViewer differences={differencesOf(noisyRun)} hasSecondary />);

    const [real, noise] = screen.getAllByRole("listitem");
    expect(within(real).getByText("Real difference")).toBeInTheDocument();
    expect(within(real).getByText("$.total")).toBeInTheDocument();
    expect(within(real).getAllByText("42")).toHaveLength(2);
    expect(within(real).getByText("99")).toBeInTheDocument();
    expect(within(noise).getByText("Noise")).toBeInTheDocument();
    expect(within(noise).getByText(/The references disagree here/)).toBeInTheDocument();
  });

  it("names missing values and leaves out a second reference that was not used", () => {
    const [difference] = differencesOf(runFixture);
    render(<DiffViewer differences={[{ ...difference, candidate: null }]} hasSecondary={false} />);

    expect(screen.getByText("Not present")).toBeInTheDocument();
    expect(screen.queryByText("Second reference")).not.toBeInTheDocument();
  });
});
