// Tests for splitting the launch options into arguments: whitespace, quotes, escapes, errors.
import { describe, expect, it } from "vitest";
import { splitArgs } from "./args";

describe("splitArgs", () => {
  const args = (text: string) => {
    const split = splitArgs(text);
    if (!split.ok) throw new Error(split.error);
    return split.args;
  };

  it("splits on any whitespace and ignores it at the ends", () => {
    expect(args("")).toEqual([]);
    expect(args("   ")).toEqual([]);
    expect(args("  --model  opus\t--verbose\n")).toEqual(["--model", "opus", "--verbose"]);
  });

  it("groups single quotes literally", () => {
    expect(args(`--append-system-prompt 'Be brief. "No" $HOME \\n'`)).toEqual([
      "--append-system-prompt",
      'Be brief. "No" $HOME \\n',
    ]);
    expect(args("''")).toEqual([""]);
    expect(args("a'b c'd")).toEqual(["ab cd"]);
  });

  it("groups double quotes, with backslash escapes for \" \\ $ ` only", () => {
    expect(args(`"say \\"hi\\"" "a\\\\b" "\\$x" "\\\`y" "\\n"`)).toEqual([
      'say "hi"',
      "a\\b",
      "$x",
      "`y",
      "\\n",
    ]);
    expect(args(`"" x`)).toEqual(["", "x"]);
    expect(args(`--name="two words"`)).toEqual(["--name=two words"]);
  });

  it("escapes any character with a backslash outside quotes", () => {
    expect(args("two\\ words \\'q\\' \\\\")).toEqual(["two words", "'q'", "\\"]);
  });

  it("expands nothing", () => {
    expect(args("$HOME ~ *.ts $(date)")).toEqual(["$HOME", "~", "*.ts", "$(date)"]);
  });

  it("reports an unclosed quote or a trailing backslash instead of throwing", () => {
    expect(splitArgs("--model 'opus")).toEqual({
      ok: false,
      error: "A single quote is not closed.",
    });
    expect(splitArgs('--model "opus')).toEqual({
      ok: false,
      error: "A double quote is not closed.",
    });
    expect(splitArgs('"opus\\')).toEqual({ ok: false, error: "A double quote is not closed." });
    expect(splitArgs("opus\\")).toEqual({
      ok: false,
      error: "The options end with a backslash.",
    });
  });
});
