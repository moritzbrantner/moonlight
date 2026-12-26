import { useState } from "react";

type CopyBlockProps = {
  /** What the text is, used for the caption and the button name. */
  label: string;
  text: string;
};

/** A command or request with a button that copies it. */
export function CopyBlock({ label, text }: CopyBlockProps) {
  const [copied, setCopied] = useState<{ text: string; ok: boolean } | null>(null);
  const result = copied?.text === text ? copied : null;

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setCopied({ text, ok: true });
    } catch {
      setCopied({ text, ok: false });
    }
  }

  return (
    <div className="copy-block">
      <div className="copy-block__head">
        <span>{label}</span>
        <button className="small-button" onClick={() => void copy()} aria-label={`Copy ${label}`}>
          {result?.ok ? "Copied" : "Copy"}
        </button>
      </div>
      <pre tabIndex={0} aria-label={label}>
        {text}
      </pre>
      <p className="copy-block__status" role="status">
        {result && !result.ok
          ? "The browser did not allow copying. Select the text instead."
          : result && <span className="sr-only">Copied</span>}
      </p>
    </div>
  );
}
