// An optional constant is the caller's to give, and another message reference is filled.
import { checkRecord } from "parley-vous/write";
import type { Run } from "parley-vous/write";
import { emitMarked, markedSchema } from "../refs/bindings.generated";

function capture(): { run: Run; payload: () => Record<string, unknown> } {
  let seen: Record<string, unknown> = {};
  const run = { result: (record: Record<string, unknown>) => ((seen = record), 0) } as unknown as Run;
  return { run, payload: () => seen };
}
const line = (payload: Record<string, unknown>) => ({
  ...payload,
  t: 1,
  seq: 1,
  run: "r",
  _schema: { id: "mark.result", version: "1.0.0" },
});

const off = capture();
emitMarked(off.run, { enabled: false });
const on = capture();
emitMarked(on.run, { enabled: true, marker: "on" });

console.log(
  JSON.stringify({
    offHasMarker: Object.hasOwn(off.payload(), "marker"),
    offValid: checkRecord(line(off.payload()), markedSchema).ok,
    onMarker: on.payload().marker,
    onValid: checkRecord(line(on.payload()), markedSchema).ok,
    identity: on.payload().identity,
  }),
);
