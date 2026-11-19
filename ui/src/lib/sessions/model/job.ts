// A session's background-job record in words, for the second line of its row.
import type { Job, JobState } from "./session";

/** The word before the summary; `other` has none. */
const STATE_LABELS: Record<JobState, string | null> = {
  working: "Working",
  done: "Done",
  blocked: "Needs input",
  other: null,
};

/**
 * `Working · <summary>`, `Done · …`, `Needs input · …` (for `blocked`), or the bare summary
 * for `other`; null without a job or a non-blank summary.
 */
export function jobLine(job: Job | null): string | null {
  const summary = job?.summary?.trim();
  if (!job || !summary) return null;
  const label = STATE_LABELS[job.state];
  return label === null ? summary : `${label} · ${summary}`;
}
