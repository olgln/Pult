// Error text for the views: what a caught failure says, whatever was thrown.

/** The message of an `Error`, or anything else thrown as text. */
export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
