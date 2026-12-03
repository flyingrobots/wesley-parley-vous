// Runs the emit functions against a stand-in for `Run` that keeps the payload it is given.
import { runInNewContext } from "node:vm";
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

// An object of another realm inherits that realm's Object.prototype, which is not this one.
const foreignFiles = capture();
emitCountResult(foreignFiles.run, runInNewContext("({ files: 2 })") as { files: number });
const foreignOdd = capture();
emitOdd(foreignOdd.run, runInNewContext("({})") as typeof none);

// A prototype whose own prototype is null is not a realm root unless it is one's Object.prototype:
// a custom one that defines a field is a holder like any other.
const custom = Object.create(null, { files: { value: 4, enumerable: true } });
const customChain = capture();
emitCountResult(customChain.run, Object.create(custom) as { files: number });

// A Proxy that answers getOwnPropertyDescriptor as it answers get is read like any object.
const proxied = capture();
emitCountResult(
  proxied.run,
  new Proxy({} as { files: number }, {
    get: (_target, key) => (key === "files" ? 9 : undefined),
    getOwnPropertyDescriptor: (_target, key) =>
      key === "files" ? { value: 9, enumerable: true, configurable: true } : undefined,
  }),
);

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
    customFiles: customChain.payload().files,
    foreignFiles: foreignFiles.payload().files,
    foreignConstructor: own(foreignOdd.payload(), "constructor"),
    proxyFiles: proxied.payload().files,
    classFiles: instance.payload().files,
  }),
);
