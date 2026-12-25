import type { Difference } from "./run";

export type AnswerLine = { text: string; mark: Difference["verdict"] | null };

/**
 * Splits an answer into display lines and marks the ones the engine reported as different.
 * JSON is laid out one value per line so a mark points at a single field.
 */
export function answerLines(
  preview: string,
  other: string,
  differences: Pick<Difference, "kind" | "path" | "verdict">[]
): AnswerLine[] {
  const inBody = differences.filter((difference) => difference.kind === "body");
  const wholeBody = inBody.find((difference) => difference.path === "$body");
  if (wholeBody) {
    const lines = preview.split("\n");
    const shared = sharedLines(lines, other.split("\n"));
    return lines.map((text, index) => ({
      text,
      mark: shared.has(index) ? null : wholeBody.verdict
    }));
  }

  const parsed = parseUnchanged(preview);
  if (!parsed) return preview.split("\n").map((text) => ({ text, mark: null }));
  return jsonLines(parsed.value).map(({ text, path }) => ({
    text,
    mark:
      inBody.find((difference) => path !== null && isWithin(path, difference.path))?.verdict ?? null
  }));
}

/** Above this many line pairs, everything between the equal start and end counts as changed. */
const MAX_LINE_PAIRS = 250_000;

/** Indexes of the lines that also appear, in the same order, on the other side. */
function sharedLines(lines: string[], other: string[]) {
  const shared = new Set<number>();
  let start = 0;
  let end = lines.length;
  let otherEnd = other.length;
  while (start < end && start < otherEnd && lines[start] === other[start]) shared.add(start++);
  while (end > start && otherEnd > start && lines[end - 1] === other[otherEnd - 1]) {
    end -= 1;
    otherEnd -= 1;
    shared.add(end);
  }
  const height = end - start;
  const width = otherEnd - start;
  if (height * width > MAX_LINE_PAIRS) return shared;

  // common[row][column] is the length of the longest shared sequence from there to the end.
  const common = Array.from({ length: height + 1 }, () => new Array<number>(width + 1).fill(0));
  for (let row = height - 1; row >= 0; row -= 1) {
    for (let column = width - 1; column >= 0; column -= 1) {
      common[row][column] =
        lines[start + row] === other[start + column]
          ? common[row + 1][column + 1] + 1
          : Math.max(common[row + 1][column], common[row][column + 1]);
    }
  }
  let row = 0;
  let column = 0;
  while (row < height && column < width) {
    if (lines[start + row] === other[start + column]) {
      shared.add(start + row);
      row += 1;
      column += 1;
    } else if (common[row + 1][column] >= common[row][column + 1]) {
      row += 1;
    } else {
      column += 1;
    }
  }
  return shared;
}

/** Parses JSON only when printing it again keeps every number and string as it was sent. */
function parseUnchanged(text: string): { value: unknown } | null {
  try {
    const value: unknown = JSON.parse(text);
    const compact = (json: string) => json.replace(/\s/g, "");
    return compact(JSON.stringify(value)) === compact(text) ? { value } : null;
  } catch {
    return null;
  }
}

/** Closing brackets carry no path, so only the line that shows a value can be marked. */
function jsonLines(
  value: unknown,
  path = "$",
  prefix = "",
  indent = ""
): { text: string; path: string | null }[] {
  const isArray = Array.isArray(value);
  if (typeof value !== "object" || value === null || Object.keys(value).length === 0) {
    return [{ text: `${indent}${prefix}${JSON.stringify(value)}`, path }];
  }
  const children = Object.entries(value).map(([key, child]) =>
    jsonLines(
      child,
      isArray ? `${path}[${key}]` : childKeyPath(path, key),
      isArray ? "" : `${JSON.stringify(key)}: `,
      `${indent}  `
    )
  );
  for (const child of children.slice(0, -1)) child[child.length - 1].text += ",";
  return [
    { text: `${indent}${prefix}${isArray ? "[" : "{"}`, path },
    ...children.flat(),
    { text: `${indent}${isArray ? "]" : "}"}`, path: null }
  ];
}

/** Same spelling as `child_key_path` in moonlight-core. */
function childKeyPath(parent: string, key: string) {
  return /^[A-Za-z0-9_-]+$/.test(key) ? `${parent}.${key}` : `${parent}[${JSON.stringify(key)}]`;
}

function isWithin(path: string, ancestor: string) {
  return path === ancestor || path.startsWith(`${ancestor}.`) || path.startsWith(`${ancestor}[`);
}
