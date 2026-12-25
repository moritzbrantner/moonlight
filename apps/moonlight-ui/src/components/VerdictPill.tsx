import { CircleSlash, CircleCheck, TriangleAlert, Waves } from "lucide-react";
import type { Classification } from "../types";
import { VERDICT_TEXT } from "../utils/verdict";

const ICONS = {
  match: CircleCheck,
  suspicious_difference: TriangleAlert,
  suspicious_with_noise: TriangleAlert,
  reference_noise: Waves,
  target_error: CircleSlash
};

export function VerdictIcon({ verdict, size = 14 }: { verdict: Classification; size?: number }) {
  const Icon = ICONS[verdict];
  return <Icon size={size} aria-hidden="true" />;
}

export function VerdictPill({ verdict }: { verdict: Classification }) {
  return (
    <span className={`pill ${verdict}`}>
      <VerdictIcon verdict={verdict} />
      {VERDICT_TEXT[verdict].label}
    </span>
  );
}
