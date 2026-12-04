import type { EmitOutcome, StartConfig } from "../../../golden/payloads/payloads.generated";

// A payload has no `event` and no `_schema`; an optional field may be omitted.
const start: StartConfig = { tool: "count", retries: 3 };

// An unbounded integer may be a bigint, beyond 2^53 - 1; a bounded one is a number.
const wide: StartConfig = {
  tool: "count", retries: 0, budget: 9007199254740993n,
  limits: [{ name: "lines", most: 9007199254740993n }], context: null,
};

// A payload nests another payload.
export const outcome: EmitOutcome = { outcome: "accepted", start };
export const configs: StartConfig[] = [start, wide];
