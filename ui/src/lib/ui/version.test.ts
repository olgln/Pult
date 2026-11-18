// Tests for the version label and loading the version.
import { describe, expect, it } from "vitest";
import { loadVersion, versionLabel } from "./version";

describe("versionLabel", () => {
  it("shows an ellipsis while loading", () => {
    expect(versionLabel({ kind: "loading" })).toBe("…");
  });

  it("prefixes a loaded version with v", () => {
    expect(versionLabel({ kind: "ready", version: "0.1.0" })).toBe("v0.1.0");
  });

  it("says when the version could not be loaded", () => {
    expect(versionLabel({ kind: "failed" })).toBe("Version unavailable");
  });
});

describe("loadVersion", () => {
  it("is ready with the version the call returns", async () => {
    await expect(loadVersion(() => Promise.resolve("0.1.0"))).resolves.toEqual({
      kind: "ready",
      version: "0.1.0",
    });
  });

  it("has failed when the call rejects", async () => {
    await expect(loadVersion(() => Promise.reject(new Error("no backend")))).resolves.toEqual({
      kind: "failed",
    });
  });
});
