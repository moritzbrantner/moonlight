import type { Adapter, TargetObservation } from "../types";
import { answerLines } from "../utils/answer";
import { formatDuration, formatNumber } from "../utils/format";
import type { Difference } from "../utils/run";

type TargetCardProps = {
  title: string;
  /** What this side stands for, in a few words. */
  role?: string;
  adapter?: Adapter;
  target: TargetObservation | null;
  /** The answer on the other side, needed to mark changed lines in plain text. */
  other?: TargetObservation | null;
  differences?: Difference[];
  timeNote?: string | null;
};

const MARK = {
  real: { sign: "≠", name: "Real difference: " },
  noise: { sign: "~", name: "Noise: " },
  failed: { sign: "!", name: "Not comparable: " }
};

export function TargetCard({
  title,
  role,
  adapter = "http",
  target,
  other = null,
  differences = [],
  timeNote = null
}: TargetCardProps) {
  const timeout = target?.error?.toLowerCase().includes("timed out") ?? false;
  const headers = Object.entries(target?.headers ?? {});
  return (
    <div className={`target-card ${target?.error ? "failed" : ""}`}>
      <h3>{title}</h3>
      {role && <p className="target-card__role">{role}</p>}
      {target ? (
        <>
          <dl>
            <dt>{adapter === "http" ? "Status" : "Exit code"}</dt>
            <dd>{target.status ?? "none"}</dd>
            <dt>Time</dt>
            <dd>
              {formatDuration(target.latency_ms)}
              {timeNote && <span className="time-note"> ({timeNote})</span>}
            </dd>
            <dt>Size</dt>
            <dd>{formatNumber(target.body.size_bytes)} bytes</dd>
          </dl>
          {target.error && (
            <p className="error-text">
              {timeout ? `Timeout: ${target.error}` : `Failed: ${target.error}`}
            </p>
          )}
          {target.body.preview ? (
            <pre className="answer" tabIndex={0} aria-label={`${title} answer`}>
              {answerLines(target.body.preview, other?.body.preview ?? "", differences).map(
                ({ text, mark }, index) => (
                  <span key={index} className={`answer__line ${mark ?? ""}`}>
                    <span className="answer__sign" aria-hidden="true">
                      {mark ? MARK[mark].sign : ""}
                    </span>
                    <span className="answer__text">
                      {mark && <span className="sr-only">{MARK[mark].name}</span>}
                      {text}
                      {"\n"}
                    </span>
                  </span>
                )
              )}
            </pre>
          ) : (
            <p className="target-card__none">Empty answer</p>
          )}
          {target.body.truncated && (
            <p className="target-card__none">
              Moonlight stored only the start of this answer. It compared all of it.
            </p>
          )}
          {target.stderr?.preview && (
            <>
              <h4>Error output</h4>
              <pre tabIndex={0} aria-label={`${title} error output`}>
                {target.stderr.preview}
              </pre>
            </>
          )}
          {headers.length > 0 && (
            <details>
              <summary>Headers ({headers.length})</summary>
              <dl className="headers">
                {headers.map(([name, value]) => (
                  <div key={name}>
                    <dt>{name}</dt>
                    <dd>{value}</dd>
                  </div>
                ))}
              </dl>
            </details>
          )}
        </>
      ) : (
        <p className="target-card__none">Not used for this comparison.</p>
      )}
    </div>
  );
}
