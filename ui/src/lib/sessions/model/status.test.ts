// Tests for the status list, its labels, and its sync with the Rust enum.
import { describe, expect, it } from "vitest";
import shared from "../../../../../crates/core/tests/fixtures/statuses.json";
import { STATUSES, isLive, statusLabel } from "./status";

describe("STATUSES", () => {
  it("matches the list shared with pult-core (crates/core/tests/fixtures/statuses.json)", () => {
    expect([...STATUSES]).toEqual(shared);
  });
});

describe("statusLabel", () => {
  it("names every state in words", () => {
    expect(STATUSES.map(statusLabel)).toEqual([
      "Working",
      "Needs you",
      "Done",
      "Idle",
      "Error",
      "Not running",
    ]);
  });
});

describe("isLive", () => {
  it("is false only for sessions that are not running", () => {
    expect(STATUSES.filter((s) => !isLive(s))).toEqual(["not_running"]);
  });
});
