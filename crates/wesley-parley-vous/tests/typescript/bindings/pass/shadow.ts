import type { Run } from "parley-vous/write";
import { emitOmit, emitPick, emitRequired, readRequired } from "../shadow/bindings.generated";

export function handler(run: Run): void {
  emitRequired(run, { event: "a", count: 1 });
  emitPick(run, { count: 2 });
  emitOmit(run, { count: 3 });
  readRequired({});
}
