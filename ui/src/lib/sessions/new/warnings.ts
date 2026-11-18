// Warnings about the launch options of a new session: a channel, and resuming (which the backend refuses too).

/** A warning shown before starting; a `blocking` one disables Start. */
export interface LaunchWarning {
  text: string;
  blocking: boolean;
}

export const CHANNELS_WARNING: LaunchWarning = {
  text: "Only one process can poll a bot. Do not start a second session with the same channel.",
  blocking: false,
};

export const RESUME_WARNING: LaunchWarning = {
  text: "Resuming is done by clicking a session in the list, not here.",
  blocking: true,
};

const RESUME_FLAGS = ["--resume", "-r", "--continue", "-c", "--session-id"];

/** Whether `arg` is `flag`, alone or as `flag=value`. */
function isFlag(arg: string, flag: string): boolean {
  return arg === flag || arg.startsWith(`${flag}=`);
}

/** The warnings for these launch options: a channel, and resuming (which the backend refuses too). */
export function launchWarnings(args: readonly string[]): LaunchWarning[] {
  const warnings: LaunchWarning[] = [];
  if (args.some((a) => isFlag(a, "--channels"))) warnings.push(CHANNELS_WARNING);
  if (args.some((a) => RESUME_FLAGS.some((flag) => isFlag(a, flag)))) {
    warnings.push(RESUME_WARNING);
  }
  return warnings;
}
