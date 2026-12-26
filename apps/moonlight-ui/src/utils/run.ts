import type {
  Adapter,
  ComparisonRun,
  ComparisonRunListItem,
  DiffEntry,
  DiffKind,
  RunInput
} from "../types";
import { countOf } from "./format";

export const ADAPTER_LABEL: Record<Adapter, string> = {
  http: "HTTP request",
  cli: "Command",
  project: "Project check"
};

export function runTitle(input: RunInput) {
  if ("method" in input) {
    return `${input.method} ${input.path}${input.query ? `?${input.query}` : ""}`;
  }
  if ("project" in input) {
    return `${input.project} / ${input.check_id}`;
  }
  return input.candidate_command;
}

export function statusName(adapter: Adapter) {
  return adapter === "http" ? "status" : "exit code";
}

/** The row text under a title: what both sides returned and how much differs. */
export function rowSummary(run: ComparisonRunListItem) {
  const name = statusName(run.adapter);
  const { primary_status: reference, candidate_status: candidate } = run;
  const say = (status: number | null) => (status === null ? "no answer" : `${name} ${status}`);
  const statuses =
    reference === candidate
      ? reference === null
        ? "No answer from either side"
        : `Both returned ${say(reference)}`
      : `Reference: ${say(reference)}, candidate: ${say(candidate)}`;
  if (run.classification === "target_error") return statuses;
  const counts = [
    run.diff_count > 0 && countOf(run.diff_count, "real difference"),
    run.noise_count > 0 && countOf(run.noise_count, "noisy value")
  ].filter(Boolean);
  return counts.length > 0 ? `${statuses}, ${counts.join(", ")}` : statuses;
}

export type Difference = {
  kind: DiffKind;
  path: string;
  primary: string | null;
  candidate: string | null;
  secondary: string | null;
  verdict: "real" | "noise" | "failed";
  reason: string;
};

/**
 * Joins the engine's three lists into one entry per place. The engine records the candidate
 * against the primary and the secondary against the primary separately; a place missing from one
 * of those lists means that side equals the primary there.
 */
export function differencesOf(run: ComparisonRun): Difference[] {
  const { raw_candidate_diffs, reference_noise, noise_filtered_diffs } = run.comparison;
  const keyOf = (diff: DiffEntry) => `${diff.kind} ${diff.path}`;
  const candidateDiffs = new Map(raw_candidate_diffs.map((diff) => [keyOf(diff), diff]));
  const noise = new Map(reference_noise.map((diff) => [keyOf(diff), diff]));
  const real = new Set(noise_filtered_diffs.map(keyOf));

  const differences = [...new Map([...candidateDiffs, ...noise]).keys()].map((key) => {
    const candidateDiff = candidateDiffs.get(key);
    const noiseDiff = noise.get(key);
    const { kind, path, primary } = (candidateDiff ?? noiseDiff)!;
    const isReal = real.has(key);
    const failed = run.comparison.classification === "target_error";
    let reason: string;
    if (failed) {
      reason = "One side failed, so this place could not be compared.";
    } else if (isReal && noiseDiff) {
      reason = "The references disagree here too, but the candidate matches neither of them.";
    } else if (isReal) {
      reason = run.secondary
        ? "Both references agree here. Only the candidate is different."
        : "There was no second reference, so Moonlight cannot tell if this value is unstable.";
    } else {
      reason = candidateDiff
        ? "The references disagree here, and the candidate matches the second one."
        : "The references disagree here, and the candidate matches the first one.";
    }
    return {
      kind,
      path,
      primary,
      candidate: candidateDiff ? candidateDiff.candidate : primary,
      secondary: noiseDiff ? noiseDiff.secondary : run.secondary ? primary : null,
      verdict: failed ? ("failed" as const) : isReal ? ("real" as const) : ("noise" as const),
      reason
    };
  });
  return differences.sort(
    (left, right) => Number(right.verdict === "real") - Number(left.verdict === "real")
  );
}

/** One or two sentences that say what the verdict means for this comparison. */
export function verdictSentence(run: ComparisonRun) {
  const { classification, noise_filtered_diffs, reference_noise } = run.comparison;
  const places = countOf(noise_filtered_diffs.length, "place");
  const noisy = countOf(reference_noise.length, "place");
  switch (classification) {
    case "match":
      return "Every answer is the same. There is nothing to check.";
    case "suspicious_difference":
      return run.secondary
        ? `The candidate differs from the reference in ${places}, and the second reference does not. Check whether you meant to change this.`
        : `The candidate differs from the reference in ${places}. Check whether you meant to change this.`;
    case "suspicious_with_noise":
      return `The candidate differs from the reference in ${places} that noise does not explain. The two references also disagree with each other in ${noisy}.`;
    case "reference_noise":
      return `The two references disagree with each other in ${noisy}, and the candidate always matches one of them. This is not a change in the candidate.`;
    case "target_error": {
      const failed = [
        run.primary.error && "The reference",
        run.candidate.error && "The candidate",
        run.secondary?.error && "The second reference"
      ].filter(Boolean);
      return `${failed.join(" and ") || "One side"} gave no complete answer, so the answers could not be compared.`;
    }
  }
}
