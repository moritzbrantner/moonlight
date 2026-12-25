import { describe, expect, it } from "vitest";
import { answerLines } from "./answer";

const marked = (lines: ReturnType<typeof answerLines>) =>
  lines.filter((line) => line.mark).map((line) => `${line.mark}: ${line.text.trim()}`);

describe("answerLines", () => {
  it("marks the JSON field a difference points at, also inside lists and odd keys", () => {
    const lines = answerLines('{"a":[1,{"b":2}],"odd key":3,"c":4}', "", [
      { kind: "body", path: "$.a[1].b", verdict: "real" },
      { kind: "body", path: '$["odd key"]', verdict: "noise" }
    ]);

    expect(marked(lines)).toEqual(['real: "b": 2', 'noise: "odd key": 3,']);
  });

  it("marks only the changed lines of a text answer", () => {
    const lines = answerLines("one\ntwo\nthree\nfour", "one\n2\nthree\n4", [
      { kind: "body", path: "$body", verdict: "real" }
    ]);

    expect(marked(lines)).toEqual(["real: two", "real: four"]);
  });

  it("shows JSON as it was sent when laying it out would change a number", () => {
    expect(answerLines('{"id":12345678901234567890}', "", [])).toEqual([
      { text: '{"id":12345678901234567890}', mark: null }
    ]);
  });
});
