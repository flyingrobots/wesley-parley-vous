// A Proxy that reports itself as its own prototype must not make the field lookup loop forever.
import type { Run } from "parley-vous/write";
import { emitListResult } from "../wide/bindings.generated";

let payload: Record<string, unknown> = {};
const run = { result: (record: Record<string, unknown>) => ((payload = record), 0) } as unknown as Run;

const self: object = new Proxy({ entries: [] }, { getPrototypeOf: () => self });
// `note` is optional and absent: the walk meets the proxy again and again.
emitListResult(run, self as { entries: never[] });
console.log(JSON.stringify({ entries: Array.isArray(payload.entries), note: Object.hasOwn(payload, "note") }));
