// Tests for the job line: each state's label, a bare summary for `other`, nothing without a summary.
import { describe, expect, it } from "vitest";
import { jobLine } from "./job";

describe("jobLine", () => {
  it("puts the state's label before the summary", () => {
    expect(jobLine({ state: "working", summary: "Migrating the schema" })).toBe(
      "Working · Migrating the schema",
    );
    expect(jobLine({ state: "done", summary: "Tests pass" })).toBe("Done · Tests pass");
    expect(jobLine({ state: "blocked", summary: "Which branch?" })).toBe("Needs input · Which branch?");
  });

  it("shows the bare summary for any other state", () => {
    expect(jobLine({ state: "other", summary: " Paused " })).toBe("Paused");
  });

  it("is null without a job or a summary", () => {
    expect(jobLine(null)).toBeNull();
    expect(jobLine({ state: "working", summary: null })).toBeNull();
    expect(jobLine({ state: "done", summary: "  " })).toBeNull();
  });
});
