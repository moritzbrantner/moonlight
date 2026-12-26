export function formatMs(value: number | null) {
  return value === null ? "-" : value.toFixed(2);
}

export function formatNumber(value: number, maximumFractionDigits = 2) {
  return new Intl.NumberFormat("en", { maximumFractionDigits }).format(value);
}

/** "24 ms" below a second, "1.84 s" from there on. */
export function formatDuration(ms: number) {
  return Math.abs(ms) < 1000 ? `${formatNumber(ms, 1)} ms` : `${formatNumber(ms / 1000)} s`;
}

export function countOf(count: number, noun: string) {
  return `${formatNumber(count)} ${noun}${count === 1 ? "" : "s"}`;
}
