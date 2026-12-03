// Runs the emit functions against a stand-in for `Run` that keeps the payload it is given.
import type { Run } from "parley-vous/write";
import { emitCountResult } from "../count/bindings.generated";
import { emitOdd } from "../proto/bindings.generated";
import { emitListResult } from "../wide/bindings.generated";

function capture(): { run: Run; payload: () => Record<string, unknown> } {
  let seen: Record<string, unknown> = {};
  const run = { result: (record: Record<string, unknown>) => ((seen = record), 0) } as unknown as Run;
  return { run, payload: () => seen };
}

// TypeScript reads `{}` as having an inherited `constructor: Function`, which an optional
// `constructor?: string` refuses, so the fields-less value is cast.
const none = {} as unknown as Parameters<typeof emitOdd>[1];

// An omitted optional field named __proto__ is not read from the prototype.
const odd = capture();
emitOdd(odd.run, none);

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
emitOdd(given.run, Object.defineProperty({}, "__proto__", { value: "x", enumerable: true }) as typeof none);

// A getter on the prototype of a class instance is a value the caller gave.
class Counter {
  get files(): number {
    return 7;
  }
}
const instance = capture();
emitCountResult(instance.run, new Counter());

// A value a host put on Object.prototype is no value the caller gave.
const hosted = capture();
(Object.prototype as Record<string, unknown>).note = "from the host";
try {
  emitListResult(hosted.run, { entries: [] });
} finally {
  delete (Object.prototype as Record<string, unknown>).note;
}

// `constructor` omitted is absent; given as an own property it is sent.
const noConstructor = capture();
emitOdd(noConstructor.run, none);
const withConstructor = capture();
emitOdd(withConstructor.run, { constructor: "c" });

const own = (o: object, k: string) => Object.hasOwn(o, k);
console.log(
  JSON.stringify({
    oddKeys: Object.getOwnPropertyNames(odd.payload()),
    oddPrototypeIsObject: Object.getPrototypeOf(odd.payload()) === Object.prototype,
    note: once.payload().note,
    reads,
    givenProtoOwn: own(given.payload(), "__proto__"),
    givenProto: Object.getOwnPropertyDescriptor(given.payload(), "__proto__")?.value,
    hostedNote: own(hosted.payload(), "note"),
    oddHasConstructor: own(noConstructor.payload(), "constructor"),
    givenConstructor: withConstructor.payload().constructor,
    classFiles: instance.payload().files,
  }),
);
