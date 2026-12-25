import { describe, expect, it } from "vitest";
import { demoRunList, demoRuns } from "../demoData";
import { differencesOf, rowSummary, verdictSentence } from "./run";

const runOf = (id: string) => demoRuns.find((run) => run.id === id)!;

describe("differencesOf", () => {
  it("fills in the side the engine leaves out because it equals the primary", () => {
    const [real, noise] = differencesOf(runOf("demo-noisy-regression"));

    expect(real).toMatchObject({
      path: "$.total",
      primary: "42",
      candidate: "99",
      secondary: "42",
      verdict: "real"
    });
    expect(noise).toMatchObject({
      path: "$.region",
      primary: '"eu-primary"',
      candidate: '"eu-primary"',
      secondary: '"eu-secondary"',
      verdict: "noise"
    });
  });

  it("does not claim a second reference that was not used", () => {
    const [status] = differencesOf(runOf("demo-project"));

    expect(status.secondary).toBeNull();
    expect(status.reason).toMatch(/no second reference/i);
  });
});

describe("rowSummary", () => {
  it("says in words what both sides returned", () => {
    const summaries = Object.fromEntries(demoRunList.map((run) => [run.id, rowSummary(run)]));

    expect(summaries["demo-regression"]).toBe("Both returned status 200, 1 real difference");
    expect(summaries["demo-project"]).toBe(
      "Reference: exit code 0, candidate: exit code 101, 2 real differences"
    );
    expect(summaries["demo-timeout"]).toBe("Reference: status 200, candidate: no answer");
  });
});

describe("verdictSentence", () => {
  it("names the side that failed", () => {
    expect(verdictSentence(runOf("demo-timeout"))).toMatch(
      /^The candidate gave no complete answer/
    );
  });
});
