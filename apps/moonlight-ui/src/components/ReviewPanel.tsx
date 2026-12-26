import type { DiffEntry, ReviewStatus, RunReviewState } from "../types";

export type ReviewChange = { status: ReviewStatus; note?: string | null; tags?: string[] };

type ReviewPanelProps = {
  review: RunReviewState | null;
  error?: string | null;
  noise: DiffEntry[];
  /** False on the example site, where a decision is gone after a reload. */
  saved: boolean;
  onUpdateReview: (update: ReviewChange) => void;
};

const DECISIONS: { status: ReviewStatus; label: string }[] = [
  { status: "accepted", label: "Accept" },
  { status: "ignored", label: "Ignore" },
  { status: "fixed", label: "Fixed" }
];

const STATUS_TEXT: Record<ReviewStatus, string> = {
  new: "Not reviewed yet",
  accepted: "Accepted",
  ignored: "Ignored",
  fixed: "Fixed"
};

export function ReviewPanel({
  review,
  error = null,
  noise,
  saved,
  onUpdateReview
}: ReviewPanelProps) {
  const status = review?.status ?? "new";
  const note = review?.note ?? null;
  const tags = review?.tags ?? [];
  const suggestions = noise
    .slice(0, 3)
    .map((diff) => `ignore:${diff.path}`)
    .filter((tag) => !tags.includes(tag));

  return (
    <section className="review">
      <div className="section-heading">
        <h3>Your review</h3>
        <span className="review-status" role="status">
          {STATUS_TEXT[status]}
        </span>
      </div>
      <div className="review-actions" role="group" aria-label="Decision">
        {DECISIONS.map((decision) => (
          <button
            key={decision.status}
            className="small-button"
            aria-pressed={status === decision.status}
            onClick={() => onUpdateReview({ status: decision.status, note, tags })}
          >
            {decision.label}
          </button>
        ))}
      </div>
      <label className="review-note">
        Note
        <input
          value={note ?? ""}
          onChange={(event) => onUpdateReview({ status, note: event.target.value, tags })}
        />
      </label>
      {(tags.length > 0 || suggestions.length > 0) && (
        <div className="review-tags">
          {tags.length > 0 && (
            <ul aria-label="Tags">
              {tags.map((tag) => (
                <li key={tag}>{tag}</li>
              ))}
            </ul>
          )}
          {suggestions.map((tag) => (
            <button
              key={tag}
              className="small-button"
              onClick={() => onUpdateReview({ status, note, tags: [...tags, tag] })}
            >
              Add tag {tag}
            </button>
          ))}
        </div>
      )}
      {error && (
        <p className="error-text review-hint" role="alert">
          {error}
        </p>
      )}
      {!saved && (
        <p className="review-hint">
          Try it out: on this example page your review is kept until you reload.
        </p>
      )}
    </section>
  );
}
