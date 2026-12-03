import type { Run } from "parley-vous/write";
import { emitCountResult } from "../count/bindings.generated";

// A variable is not a fresh literal, so excess-property checking does not apply to it: the
// parameter type itself must forbid the keys the writer owns.
const given = { files: 2, seq: 4 };

export function handler(run: Run): number {
  return emitCountResult(run, given);
}
