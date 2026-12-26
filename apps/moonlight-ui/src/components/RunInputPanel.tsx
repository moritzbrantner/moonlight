import type { ComparisonRun } from "../types";
import { runTitle } from "../utils/run";
import { CopyBlock } from "./CopyBlock";

/** What was sent to every side: the request, or the command each side ran. */
export function RunInputPanel({ run }: { run: ComparisonRun }) {
  const { input } = run;
  if ("method" in input) {
    return (
      <section className="run-input">
        <CopyBlock label="Request" text={runTitle(input)} />
        {run.request_body.preview && (
          <CopyBlock label="Request body" text={run.request_body.preview} />
        )}
      </section>
    );
  }

  const { primary_command, candidate_command, secondary_command } = input;
  const shared =
    primary_command === candidate_command &&
    (secondary_command === null || secondary_command === primary_command);
  return (
    <section className="run-input">
      {"project" in input && (
        <p>
          Compared <code>{input.candidate_source}</code> with <code>{input.baseline_ref}</code> in{" "}
          <code>{input.repo}</code>.
        </p>
      )}
      {shared ? (
        <CopyBlock label="Command run on every side" text={primary_command} />
      ) : (
        <>
          <CopyBlock label="Reference command" text={primary_command} />
          <CopyBlock label="Candidate command" text={candidate_command} />
          {secondary_command !== null && (
            <CopyBlock label="Second reference command" text={secondary_command} />
          )}
        </>
      )}
    </section>
  );
}
