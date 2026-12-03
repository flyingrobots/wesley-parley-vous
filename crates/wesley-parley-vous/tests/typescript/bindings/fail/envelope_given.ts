import type { Run } from "parley-vous/write";
import { emitCountResult } from "../count/bindings.generated";

// The writer owns the envelope, and the function fills `event`: neither is a parameter.
export function handler(run: Run): number {
  return emitCountResult(run, { files: 3, event: "result", seq: 4 });
}
