import type { Run } from "parley-vous/write";
import { emitOptionalEnumEvent } from "../refs/bindings.generated";

// The SDL marks `event` optional, but every line carries it: the caller must name it.
export function handler(run: Run): number {
  return emitOptionalEnumEvent(run, {});
}
