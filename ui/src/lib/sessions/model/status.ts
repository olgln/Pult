// Session status: the TS mirror of `pult_core::model::Status`, with its label in words.

/**
 * Every status, in the order of the Rust enum. The values are the enum's serde names;
 * `crates/core/tests/fixtures/statuses.json` holds the same list and both sides test it.
 */
export const STATUSES = [
  "working",
  "needs_you",
  "done",
  "idle",
  "error",
  "not_running",
] as const;

export type Status = (typeof STATUSES)[number];

const LABELS: Record<Status, string> = {
  working: "Working",
  needs_you: "Needs you",
  done: "Done",
  idle: "Idle",
  error: "Error",
  not_running: "Not running",
};

/** The state in words, as shown in the header and read out for the lamp. */
export function statusLabel(status: Status): string {
  return LABELS[status];
}

/** Whether a session with this status has a live process. */
export function isLive(status: Status): boolean {
  return status !== "not_running";
}
