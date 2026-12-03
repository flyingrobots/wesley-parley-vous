// The `count` tool, written against the generated bindings and Parley-vous's public `parley-vous/write`.
import { defineTool, main } from "parley-vous/write";
import { countResultEmits, emitCountResult, type CountResultFields } from "./bindings.generated";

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
    // A caller the type system did not stop (a cast, or plain JavaScript) hands over keys the writer
    // owns. The function sends the declared fields only, so the writer's refusal never fires.
    const given = { files: 2, seq: 4, t: 1, run: "x", event: "other" } as unknown as CountResultFields;
    emitCountResult(run, given);
  },
  { resolved: (_args, command) => ({ command, args: [] }) },
);
process.exit(status);
