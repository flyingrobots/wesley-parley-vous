// An optional constant is the caller's to give, and another message reference is filled.
import { checkRecord, parseExact } from "parley-vous/write";
import type { Run } from "parley-vous/write";
import { emitMarked, emitBig, emitOptionalEnumEvent, emitOptionalEvent, markedSchema } from "../refs/bindings.generated";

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

const optionalEvent = capture();
emitOptionalEvent(optionalEvent.run);

const enumEvent = capture();
emitOptionalEnumEvent(enumEvent.run, { event: "b" });

// What the pinned package reads for an integer beyond 2^53 - 1 is a bigint, and the emit function
// takes one.
const parsed = parseExact('{"amount":9007199254740993,"wide":9007199254740993}');
const big = capture();
emitBig(big.run, { amount: 9007199254740993n, wide: 9007199254740993n, small: 3 });

console.log(
  JSON.stringify({
    parsedAmountType: parsed.ok ? typeof (parsed.value as { amount: unknown }).amount : "not ok",
    parsedWideType: parsed.ok ? typeof (parsed.value as { wide: unknown }).wide : "not ok",
    bigWideType: typeof big.payload().wide,
    bigWideExact: big.payload().wide === 9007199254740993n,
    bigAmountType: typeof big.payload().amount,
    bigAmountExact: big.payload().amount === 9007199254740993n,
    enumEvent: enumEvent.payload().event,
    optionalEvent: optionalEvent.payload().event,
    offHasMarker: Object.hasOwn(off.payload(), "marker"),
    offValid: checkRecord(line(off.payload()), markedSchema).ok,
    onMarker: on.payload().marker,
    onValid: checkRecord(line(on.payload()), markedSchema).ok,
    identity: on.payload().identity,
  }),
);
