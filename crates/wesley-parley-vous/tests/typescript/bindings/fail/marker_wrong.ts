import type { Run } from "parley-vous/write";
import { emitMarked } from "../refs/bindings.generated";

// The optional constant has one value.
export function handler(run: Run): number {
  return emitMarked(run, { enabled: true, marker: "off" });
}
