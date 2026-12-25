import type { DiffKind } from "../types";
import type { Difference } from "../utils/run";

type DiffViewerProps = {
  differences: Difference[];
  hasSecondary: boolean;
};

const PLACE: Record<DiffKind, string> = {
  status: "Status or exit code",
  header: "Header",
  body: "Answer field",
  stderr: "Error output",
  target_error: "Failure"
};

const VERDICT = {
  real: { sign: "≠", label: "Real difference" },
  noise: { sign: "~", label: "Noise" },
  failed: { sign: "!", label: "Not comparable" }
};

/** Places without a path of their own are named by their kind alone. */
const PLAIN_PATHS = ["$status", "$stderr", "$target_error"];

function placeOf({ kind, path }: Difference) {
  if (path === "$body") return { label: "Whole answer", detail: null };
  if (PLAIN_PATHS.includes(path)) return { label: PLACE[kind], detail: null };
  return { label: PLACE[kind], detail: path.replace(/^\$\.headers\./, "") };
}

function Value({
  name,
  value,
  kind,
  odd
}: {
  name: string;
  value: string | null;
  kind: DiffKind;
  odd: boolean;
}) {
  const missing =
    value === ""
      ? "Empty"
      : kind === "target_error"
        ? "No failure"
        : kind === "status"
          ? "No answer"
          : "Not present";
  return (
    <div className={odd ? "diff-value diff-value--odd" : "diff-value"}>
      <dt>{name}</dt>
      <dd>
        {!value ? (
          <em>{missing}</em>
        ) : (
          <code tabIndex={value.length > 200 ? 0 : undefined}>{value}</code>
        )}
      </dd>
    </div>
  );
}

export function DiffViewer({ differences, hasSecondary }: DiffViewerProps) {
  return (
    <section className="diff-viewer">
      <div className="section-heading">
        <h3>What differs</h3>
        <span>{differences.length}</span>
      </div>
      {differences.length === 0 ? (
        <p className="empty">Nothing differs.</p>
      ) : (
        <ul className="diff-table">
          {differences.map((difference) => {
            const { kind, path, primary, candidate, secondary, verdict, reason } = difference;
            const place = placeOf(difference);
            return (
              <li className={`diff-row ${verdict}`} key={`${kind}-${path}`}>
                <div className="diff-row__head">
                  <span className="diff-mark" aria-hidden="true">
                    {VERDICT[verdict].sign}
                  </span>
                  <strong>{VERDICT[verdict].label}</strong>
                  <span>
                    {place.label} {place.detail && <code>{place.detail}</code>}
                  </span>
                </div>
                <dl>
                  <Value name="Reference" value={primary} kind={kind} odd={false} />
                  <Value
                    name="Candidate"
                    value={candidate}
                    kind={kind}
                    odd={candidate !== primary}
                  />
                  {hasSecondary && (
                    <Value
                      name="Second reference"
                      value={secondary}
                      kind={kind}
                      odd={secondary !== primary}
                    />
                  )}
                </dl>
                <p>{reason}</p>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
