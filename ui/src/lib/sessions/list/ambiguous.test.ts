// Tests for same-titled sessions: only within one project, and only exact titles.
import { describe, expect, it } from "vitest";
import { ambiguousTitles } from "./ambiguous";
import { makeSession, stoppedSession } from "../../../testing/session";

const sorted = (ids: ReadonlySet<string>) => [...ids].sort();

describe("ambiguousTitles", () => {
  it("is empty for an empty list or distinct titles", () => {
    expect(sorted(ambiguousTitles([]))).toEqual([]);
    const list = [makeSession({ id: "a", title: "One" }), makeSession({ id: "b", title: "Two" })];
    expect(sorted(ambiguousTitles(list))).toEqual([]);
  });

  it("names every session of a project that shares its title, running or not", () => {
    const list = [
      makeSession({ id: "a", title: "Fix login" }),
      stoppedSession({ id: "b", title: "Fix login" }),
      stoppedSession({ id: "c", title: "Fix login", archived: true }),
      makeSession({ id: "d", title: "Other" }),
    ];
    expect(sorted(ambiguousTitles(list))).toEqual(["a", "b", "c"]);
  });

  it("does not pair titles across projects or that differ in case", () => {
    const list = [
      makeSession({ id: "a", title: "Fix login", project: "acme-api" }),
      makeSession({ id: "b", title: "Fix login", project: "docs-site" }),
      makeSession({ id: "c", title: "fix login", project: "acme-api" }),
    ];
    expect(sorted(ambiguousTitles(list))).toEqual([]);
  });
});
