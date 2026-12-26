import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { runFixture, targetErrorFixture, targetWithStderrFixture } from "../test/fixtures";
import { TargetCard } from "./TargetCard";

describe("TargetCard", () => {
  it("renders status, latency, body metadata, and preview", () => {
    render(<TargetCard title="Candidate" target={runFixture.candidate} />);

    expect(screen.getByRole("heading", { name: "Candidate" })).toBeInTheDocument();
    expect(screen.getByText(String(runFixture.candidate.status))).toBeInTheDocument();
    expect(screen.getByText(`${runFixture.candidate.latency_ms} ms`)).toBeInTheDocument();
    expect(screen.getByText(`${runFixture.candidate.body.size_bytes} bytes`)).toBeInTheDocument();
    expect(screen.getByLabelText("Candidate answer")).toHaveTextContent(
      '{ "status": "ok", "value": 43 }'
    );
  });

  it("renders error and stderr states", () => {
    render(
      <>
        <TargetCard title="Error target" target={targetErrorFixture} />
        <TargetCard title="Stderr target" target={targetWithStderrFixture} />
      </>
    );

    expect(screen.getByText("Failed: connection refused")).toBeInTheDocument();
    expect(screen.getByText("Empty answer")).toBeInTheDocument();
    expect(screen.getByText("warning text")).toBeInTheDocument();
  });

  it("renders disabled state for missing secondary target", () => {
    render(<TargetCard title="Second reference" target={null} />);

    expect(screen.getByRole("heading", { name: "Second reference" })).toBeInTheDocument();
    expect(screen.getByText("Not used for this comparison.")).toBeInTheDocument();
  });

  it("labels timeout errors distinctly", () => {
    render(
      <TargetCard
        title="Candidate"
        target={{
          ...targetErrorFixture,
          error: "candidate request timed out after 30000 ms"
        }}
      />
    );

    expect(screen.getByText(/Timeout: candidate request timed out/)).toBeInTheDocument();
  });
});
