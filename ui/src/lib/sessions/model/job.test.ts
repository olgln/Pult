// Tests for the job line: each state's label, a bare summary for `other`, nothing without a summary.
import { describe, expect, it } from "vitest";
import { jobLine } from "./job";

describe("jobLine", () => {
  it("puts the state's label before the summary", () => {
    expect(jobLine({ id: "0c3f563e", state: "working", summary: "Migrating the schema" })).toBe(
      "Working · Migrating the schema",
    );
    expect(jobLine({ id: "0c3f563e", state: "done", summary: "Tests pass" })).toBe("Done · Tests pass");
    expect(jobLine({ id: "0c3f563e", state: "blocked", summary: "Which branch?" })).toBe("Needs input · Which branch?");
  });

  it("shows the bare summary for any other state", () => {
    expect(jobLine({ id: "0c3f563e", state: "other", summary: " Paused " })).toBe("Paused");
  });

  it("is null without a job or a summary", () => {
    expect(jobLine(null)).toBeNull();
    expect(jobLine({ id: "0c3f563e", state: "working", summary: null })).toBeNull();
    expect(jobLine({ id: "0c3f563e", state: "done", summary: "  " })).toBeNull();
  });
});
