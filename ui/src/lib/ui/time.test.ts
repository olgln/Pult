// Tests for relative time formatting, at every unit boundary.
import { describe, expect, it } from "vitest";
import { relativeTime } from "./time";

const NOW = 1_000_000_000_000;
const ago = (ms: number) => relativeTime(NOW - ms, NOW);
const S = 1000;
const MIN = 60 * S;
const H = 60 * MIN;
const DAY = 24 * H;

describe("relativeTime", () => {
  it("counts seconds under a minute", () => {
    expect(ago(0)).toBe("0 s");
    expect(ago(40 * S)).toBe("40 s");
    expect(ago(MIN - 1)).toBe("59 s");
  });

  it("counts minutes under an hour", () => {
    expect(ago(MIN)).toBe("1 min");
    expect(ago(4 * MIN + 30 * S)).toBe("4 min");
    expect(ago(H - 1)).toBe("59 min");
  });

  it("counts hours under a day", () => {
    expect(ago(H)).toBe("1 h");
    expect(ago(DAY - 1)).toBe("23 h");
  });

  it("says yesterday for one day, then counts days", () => {
    expect(ago(DAY)).toBe("yesterday");
    expect(ago(2 * DAY - 1)).toBe("yesterday");
    expect(ago(2 * DAY)).toBe("2 days");
    expect(ago(45 * DAY)).toBe("45 days");
  });

  it("treats times in the future as now", () => {
    expect(ago(-5 * MIN)).toBe("0 s");
  });
});
