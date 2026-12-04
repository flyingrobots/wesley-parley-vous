import type { StartConfig } from "../../../golden/payloads/payloads.generated";

// An optional field is absent when unset, never null.
export const start: StartConfig = { tool: "count", retries: 3, budget: null };
