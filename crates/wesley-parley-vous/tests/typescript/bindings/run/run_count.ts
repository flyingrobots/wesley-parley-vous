// The `count` tool, written against the generated bindings and Parley-vous's public `parley-vous/write`.
import { defineTool, main } from "parley-vous/write";
import { countResultEmits, emitCountResult } from "./bindings.generated";

const tool = defineTool({
  name: "count",
  version: "0.1.0",
  commands: {
    files: {
      intent: "Count the regular files directly under the working directory",
      effects: { reads: ["<cwd>/*"], writes: [], network: false, idempotent: true },
      secrets: [],
      emits: [countResultEmits],
    },
  },
  retention: { count: 50 },
});

const status = await main(
  tool,
  ["count", "files"],
  (run) => {
    emitCountResult(run, { files: 2 });
  },
  { resolved: (_args, command) => ({ command, args: [] }) },
);
process.exit(status);
