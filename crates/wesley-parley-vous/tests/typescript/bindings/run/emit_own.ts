// Runs the emit functions against a stand-in for `Run` that keeps the payload it is given.
import type { Run } from "parley-vous/write";
import { emitOdd } from "../proto/bindings.generated";
import { emitListResult } from "../wide/bindings.generated";

function capture(): { run: Run; payload: () => Record<string, unknown> } {
  let seen: Record<string, unknown> = {};
  const run = { result: (record: Record<string, unknown>) => ((seen = record), 0) } as unknown as Run;
  return { run, payload: () => seen };
}

// An omitted optional field named __proto__ is not read from the prototype.
const odd = capture();
emitOdd(odd.run, {});

// An optional getter is read once, and what it returned is what is sent.
let reads = 0;
const once = capture();
emitListResult(once.run, {
  entries: [],
  get note() {
    reads += 1;
    return reads === 1 ? "once" : undefined;
  },
});

// An own `__proto__` the caller gave is sent as an own property.
const given = capture();
emitOdd(given.run, Object.defineProperty({}, "__proto__", { value: "x", enumerable: true }));

// A field that is not an own property of the fields object is not read from its prototype.
const inherited = capture();
emitListResult(inherited.run, Object.assign(Object.create({ note: "inherited" }), { entries: [] }));

const own = (o: object, k: string) => Object.hasOwn(o, k);
console.log(
  JSON.stringify({
    oddKeys: Object.getOwnPropertyNames(odd.payload()),
    oddPrototypeIsObject: Object.getPrototypeOf(odd.payload()) === Object.prototype,
    note: once.payload().note,
    reads,
    givenProtoOwn: own(given.payload(), "__proto__"),
    givenProto: Object.getOwnPropertyDescriptor(given.payload(), "__proto__")?.value,
    inheritedNote: own(inherited.payload(), "note"),
  }),
);
