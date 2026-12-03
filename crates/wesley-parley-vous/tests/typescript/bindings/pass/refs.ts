import type { Run } from "parley-vous/write";
import { emitMarked, emitOptionalEnumEvent } from "../refs/bindings.generated";

export function handler(run: Run): void {
  // The caller decides whether the optional constant is there.
  emitMarked(run, { enabled: false });
  emitMarked(run, { enabled: true, marker: "on" });
  emitOptionalEnumEvent(run, { event: "a" });
}
