import type { Run } from "parley-vous/write";
import { emitCountResult } from "../count/bindings.generated";

export function handler(run: Run): number {
  return emitCountResult(run, { files: "three" });
}
