// Tests for the launch option warnings: channels and resuming flags.
import { describe, expect, it } from "vitest";
import { CHANNELS_WARNING, RESUME_WARNING, launchWarnings } from "./warnings";

describe("launchWarnings", () => {
  it("has none for plain options", () => {
    expect(launchWarnings([])).toEqual([]);
    expect(launchWarnings(["--model", "opus", "--channelsx", "--resumed", "-rc"])).toEqual([]);
  });

  it("warns about a channel, with or without a value", () => {
    expect(launchWarnings(["--channels", "plugin:chat"])).toEqual([CHANNELS_WARNING]);
    expect(launchWarnings(["--channels=plugin:chat"])).toEqual([CHANNELS_WARNING]);
    expect(CHANNELS_WARNING.blocking).toBe(false);
  });

  it("blocks resuming flags", () => {
    for (const flag of ["--resume", "-r", "--continue", "-c", "--session-id", "--resume=abc"]) {
      expect(launchWarnings(["--model", "opus", flag])).toEqual([RESUME_WARNING]);
    }
    expect(RESUME_WARNING.blocking).toBe(true);
  });

  it("gives both warnings when both apply", () => {
    expect(launchWarnings(["-c", "--channels", "x"])).toEqual([CHANNELS_WARNING, RESUME_WARNING]);
  });
});
