import type { Run } from "parley-vous/write";
import { countResultEmits, emitCountResult, readCountResult } from "../count/bindings.generated";
import type { CountResult } from "../count/messages.generated";

export function handler(run: Run): number {
  return emitCountResult(run, { files: 3 });
}

export const emits = [countResultEmits];

// `files` has no maximum, so the reader can return a bigint for it (`number | bigint`).
export function files(line: unknown): number | bigint | undefined {
  const read = readCountResult(line);
  if (read.ok) {
    const value: CountResult = read.value;
    return value.files;
  }
  // The refusal is typed: its reason narrows what else it carries.
  if (read.refusal.refused === "other_version") return read.refusal.found.version.length;
  return undefined;
}
