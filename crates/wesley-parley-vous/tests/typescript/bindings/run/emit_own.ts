// Runs the emit functions against a stand-in for `Run` that keeps the payload it is given.
//
// The contract: each field is read once, with a plain property access; a function value counts as
// absent (a JSON field is never a function, and every built-in `Object.prototype` has is one,
// whichever realm it is from), except `__proto__`, which is read only as an own property. A value
// inherited from this realm's Object.prototype is never read.
import { runInNewContext } from "node:vm";
import type { Run } from "parley-vous/write";
import { emitCountResult } from "../count/bindings.generated";
import { emitOdd, emitOnlyProto } from "../proto/bindings.generated";
import { emitListResult } from "../wide/bindings.generated";

function capture(): { run: Run; payload: () => Record<string, unknown>; calls: () => number } {
  let seen: Record<string, unknown> = {};
  let calls = 0;
  const run = {
    result: (record: Record<string, unknown>) => {
      calls += 1;
      seen = record;
      return 0;
    },
  } as unknown as Run;
  return { run, payload: () => seen, calls: () => calls };
}
const own = (o: object, k: string) => Object.hasOwn(o, k);

// TypeScript reads `{}` as having inherited `constructor: Function` and `toString`, which an
// optional `constructor?: string` refuses, so the fields-less value is cast.
type OddFields = Parameters<typeof emitOdd>[1];
const none = {} as unknown as OddFields;

// An omitted optional field named __proto__, constructor or toString is absent.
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
emitOdd(given.run, Object.defineProperty({}, "__proto__", { value: "x", enumerable: true }) as OddFields);

// A getter on the prototype of a class instance is a value the caller gave.
class Counter {
  get files(): number {
    return 7;
  }
}
const instance = capture();
emitCountResult(instance.run, new Counter());

// A custom prototype whose own prototype is null defines a field, with and without a `constructor`
// of its own.
const plain = Object.create(null, { files: { value: 4, enumerable: true } });
const customPlain = capture();
emitCountResult(customPlain.run, Object.create(plain) as { files: number });
const withConstructor = Object.create(null, {
  files: { value: 5, enumerable: true },
  constructor: { value: function Custom() {}, enumerable: false },
});
const customConstructor = capture();
emitCountResult(customConstructor.run, Object.create(withConstructor) as { files: number });

// A prototype whose `constructor` getter throws does not affect reading `files`.
const throwing = Object.create(
  Object.defineProperty({ files: 6 }, "constructor", {
    get() {
      throw new Error("constructor was read");
    },
  }),
);
const throwingChain = capture();
emitCountResult(throwingChain.run, throwing as { files: number });

// An object of another realm inherits that realm's built-ins, which are functions and so absent.
const foreignOdd = capture();
emitOdd(foreignOdd.run, runInNewContext("({})") as OddFields);
const foreignFiles = capture();
emitCountResult(foreignFiles.run, runInNewContext("({ files: 2 })") as { files: number });

// A Proxy is read through getOwnPropertyDescriptor, so one that answers it as it answers get works,
// and one with only a `get` trap is not supported: its field is absent.
const proxied = capture();
emitCountResult(
  proxied.run,
  new Proxy({} as { files: number }, {
    get: (_target, key) => (key === "files" ? 9 : undefined),
    getOwnPropertyDescriptor: (_target, key) =>
      key === "files" ? { value: 9, enumerable: true, configurable: true } : undefined,
  }),
);
// A Proxy with only a `get` trap exposes no property, so a required field is missing and the
// emit function says so instead of writing a line without it.
const getOnly = capture();
let getOnlyThrew = "";
try {
  emitCountResult(
    getOnly.run,
    new Proxy({} as { files: number }, { get: (_target, key) => (key === "files" ? 9 : undefined) }),
  );
} catch (e) {
  getOnlyThrew = e instanceof TypeError ? e.message : "other";
}
// A required field that is `undefined` is missing too, and `null` is a value.
let undefinedThrew = false;
const undefinedWriter = capture();
try {
  emitCountResult(undefinedWriter.run, { files: undefined } as unknown as { files: number });
} catch (e) {
  undefinedThrew = e instanceof TypeError;
}
const nullKept = capture();
emitCountResult(nullKept.run, { files: null } as unknown as { files: number });

// Nothing on this realm's Object.prototype is read or invoked: not a data value, and not an
// accessor, which is never run.
const hosted = capture();
const hostedOwn = capture();
const hostedAccessor = capture();
const hostedEqual = capture();
const hostedDescriptor = capture();
let accessorRuns = 0;
const prototype = Object.prototype as Record<string, unknown>;
prototype.note = "from the host";
try {
  emitListResult(hosted.run, { entries: [] });
  emitListResult(hostedOwn.run, { entries: [], note: "from the host" });
  delete prototype.note;
  Object.defineProperty(Object.prototype, "note", {
    configurable: true,
    get() {
      accessorRuns += 1;
      return "from an accessor";
    },
  });
  emitListResult(hostedAccessor.run, { entries: [] });
  delete prototype.note;
  // A nearer prototype's value is the caller's even when this realm's Object.prototype holds an
  // equal one.
  prototype.files = 7;
  emitCountResult(hostedEqual.run, new Counter());
  // A descriptor object inherits from Object.prototype, so a polluted `value` or `get` must not be
  // taken for the descriptor's own.
  // Each descriptor is a null-prototype object, so installing the second getter does not read
  // the first one through the descriptor literal's own prototype.
  Object.defineProperty(
    Object.prototype,
    "value",
    Object.assign(Object.create(null), { configurable: true, get: () => 11 }),
  );
  Object.defineProperty(
    Object.prototype,
    "get",
    Object.assign(Object.create(null), { configurable: true, get: () => () => 12 }),
  );
  emitCountResult(hostedDescriptor.run, new Counter());
} finally {
  delete prototype.note;
  delete prototype.files;
  delete prototype.value;
  delete prototype.get;
}

// `__proto__` is decided by the own-descriptor miss: the prototype chain is not asked.
const protoProbe = capture();
emitOnlyProto(
  protoProbe.run,
  new Proxy({}, {
    getPrototypeOf() {
      throw new Error("the prototype was asked");
    },
  }) as Parameters<typeof emitOnlyProto>[1],
);

console.log(
  JSON.stringify({
    oddKeys: Object.getOwnPropertyNames(odd.payload()),
    oddPrototypeIsObject: Object.getPrototypeOf(odd.payload()) === Object.prototype,
    note: once.payload().note,
    reads,
    givenProtoOwn: own(given.payload(), "__proto__"),
    givenProto: Object.getOwnPropertyDescriptor(given.payload(), "__proto__")?.value,
    classFiles: instance.payload().files,
    customPlain: customPlain.payload().files,
    customConstructor: customConstructor.payload().files,
    throwing: throwingChain.payload().files,
    foreignOddKeys: Object.getOwnPropertyNames(foreignOdd.payload()),
    foreignFiles: foreignFiles.payload().files,
    proxyFiles: proxied.payload().files,
    getOnlyThrew,
    getOnlyCalls: getOnly.calls(),
    undefinedCalls: undefinedWriter.calls(),
    undefinedThrew,
    nullKept: nullKept.payload().files === null,
    hostedNote: own(hosted.payload(), "note"),
    hostedOwnNote: hostedOwn.payload().note,
    accessorRuns,
    accessorNote: own(hostedAccessor.payload(), "note"),
    descriptorFiles: hostedDescriptor.payload().files,
    protoProbe: Object.getOwnPropertyNames(protoProbe.payload()),
    equalFiles: hostedEqual.payload().files,
  }),
);
