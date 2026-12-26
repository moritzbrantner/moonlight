import type { Classification } from "../types";

/** Ordered by how much attention a verdict needs. */
export const VERDICTS: Classification[] = [
  "suspicious_difference",
  "suspicious_with_noise",
  "target_error",
  "reference_noise",
  "match"
];

export const VERDICT_TEXT: Record<
  Classification,
  { label: string; hint: string; meaning: string }
> = {
  suspicious_difference: {
    label: "Real difference",
    hint: "The candidate changed something",
    meaning: "The candidate answers differently from the reference. Check whether you meant to."
  },
  suspicious_with_noise: {
    label: "Real difference + noise",
    hint: "Changed, and other values are unstable",
    meaning:
      "The candidate answers differently, and the two references also disagree with each other somewhere."
  },
  target_error: {
    label: "Could not compare",
    hint: "A timeout or a crash",
    meaning: "At least one side gave no complete answer, for example because it timed out."
  },
  reference_noise: {
    label: "Only noise",
    hint: "The references disagree too",
    meaning:
      "The two references disagree with each other, and the candidate matches one of them each time."
  },
  match: {
    label: "Same answer",
    hint: "Nothing differs",
    meaning: "All answers are the same, apart from anything you told Moonlight to ignore."
  }
};

/** The label for a verdict name taken from a report; unknown names are shown as they are. */
export function verdictLabel(name: string) {
  const verdict = VERDICTS.find((known) => known === name);
  return verdict ? VERDICT_TEXT[verdict].label.toLowerCase() : name;
}
