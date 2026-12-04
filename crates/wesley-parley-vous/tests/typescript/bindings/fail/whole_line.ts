import type { Run } from "parley-vous/write";
import { emitCountResult } from "../count/bindings.generated";
import type { CountResult } from "../count/messages.generated";

// A whole line carries the envelope the writer owns.
export function handler(run: Run, line: CountResult): number {
  return emitCountResult(run, line);
}
