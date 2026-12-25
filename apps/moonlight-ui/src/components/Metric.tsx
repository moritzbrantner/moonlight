import type { ReactNode } from "react";

type MetricProps = {
  label: string;
  value: ReactNode;
  icon: ReactNode;
  hint: string;
  tone?: string;
  selected: boolean;
  onSelect: () => void;
};

/** A counter that filters the list to the comparisons it counts. */
export function Metric({ label, value, icon, hint, tone = "", selected, onSelect }: MetricProps) {
  return (
    <button className={`metric ${tone}`} aria-pressed={selected} onClick={onSelect}>
      <span className="metric__label">
        {icon}
        {label}
      </span>
      <strong>{value}</strong>
      <span className="metric__hint">{hint}</span>
    </button>
  );
}
