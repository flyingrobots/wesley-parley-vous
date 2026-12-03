import type { Run } from "parley-vous/write";
import { emitDone, emitListResult, readWarned } from "../wide/bindings.generated";

export function handler(run: Run): void {
  emitListResult(run, { entries: [{ path: "a", kind: "file" }] });
  emitListResult(run, { entries: [], note: "short" });
  emitDone(run);
  readWarned({});
}
