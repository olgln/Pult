// Tests for the place tag and the "cannot be opened here" note.
import { describe, expect, it } from "vitest";
import { placeNote, placeTag } from "./session";

describe("placeTag", () => {
  it("tags sessions that Pult does not own", () => {
    expect(placeTag("pult")).toBeNull();
    expect(placeTag("external")).toBe("External");
    expect(placeTag("terminal")).toBe("Elsewhere");
    expect(placeTag("background")).toBe("Elsewhere");
  });
});

describe("placeNote", () => {
  it("explains why a session outside tmux cannot be opened", () => {
    expect(placeNote("pult")).toBeNull();
    expect(placeNote("external")).toBeNull();
    expect(placeNote("terminal")).toBe(
      "Open in another terminal. Exit it there to open it here.",
    );
    expect(placeNote("background")).toBe("Background job. Open it from claude (agents view).");
  });
});
