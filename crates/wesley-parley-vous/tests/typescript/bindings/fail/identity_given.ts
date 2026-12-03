import type { Run } from "parley-vous/write";
import { emitMarked } from "../refs/bindings.generated";

// A message reference that is not `_schema` is the message's own identity, filled by the function.
export function handler(run: Run): number {
  return emitMarked(run, { enabled: true, marker: "on", identity: { id: "other", version: "9" } });
}
