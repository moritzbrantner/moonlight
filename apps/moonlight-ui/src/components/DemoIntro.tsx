import { CopyBlock } from "./CopyBlock";

type DemoIntroProps = {
  onShowOverview: () => void;
};

/** Shown on the public example site only, where most visitors do not know Moonlight yet. */
export function DemoIntro({ onShowOverview }: DemoIntroProps) {
  return (
    <section className="demo-intro">
      <div>
        <h1>Does the new version still answer like the old one?</h1>
        <p>
          Moonlight sends the same request or command to a version you trust and to a new one,
          compares the answers, and separates real differences from values that change on every
          call.
        </p>
        <p>
          <strong>This page shows made-up example data.</strong> Open a comparison to see both
          answers side by side.
        </p>
      </div>
      <div className="demo-intro__use">
        <CopyBlock
          label="Install it for your own project"
          text="cargo install moonlight-cli --locked"
        />
        <p className="demo-intro__links">
          <button className="link-button" onClick={onShowOverview}>
            How it works
          </button>
          <a href="https://github.com/moritzbrantner/moonlight/blob/main/docs/moonlight/README.md">
            Guide
          </a>
          <a href="https://github.com/moritzbrantner/moonlight">Source code</a>
        </p>
      </div>
    </section>
  );
}
