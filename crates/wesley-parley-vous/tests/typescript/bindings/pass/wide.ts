import type { Run } from "parley-vous/write";
import { emitDone, emitListResult, readWarned } from "../wide/bindings.generated";

export function handler(run: Run): void {
  emitListResult(run, { entries: [{ path: "a", kind: "file" }] });
  emitListResult(run, { entries: [], note: "short" });
  emitDone(run);
  readWarned({});
}

import { emitPhase, readPhase } from "../wide/bindings.generated";

export function phase(run: Run): number {
  readPhase({});
  // The author names the event of a message whose event is one of a set.
  return emitPhase(run, { event: "started" });
}
