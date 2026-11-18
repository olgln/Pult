// Tests for the error text shown for a caught failure.
import { describe, expect, it } from "vitest";
import { errorText } from "./errors";

describe("errorText", () => {
  it("prefers the message of an Error", () => {
    expect(errorText(new Error("boom"))).toBe("boom");
    expect(errorText("plain")).toBe("plain");
  });
});
