// A message with a rule on an optional constant, written through the real `parley-vous/write`:
// both branches of the rule, at several positions of the run's sequence.
import { defineTool, main } from "parley-vous/write";
import { emitMarked, markedEmits } from "../refs/bindings.generated";

const tool = defineTool({
  name: "mark",
  version: "0.1.0",
  commands: {
    go: {
      intent: "Emit results on both sides of a rule",
      effects: { reads: [], writes: [], network: false, idempotent: true },
      secrets: [],
      emits: [markedEmits],
    },
  },
  retention: { count: 50 },
});

const status = await main(
  tool,
  ["mark", "go"],
  (run) => {
    emitMarked(run, { enabled: false });
    run.step("between", "moves the sequence on");
    emitMarked(run, { enabled: true, marker: "on" });
    run.step("again", "moves it on again");
    run.step("and again", "and again");
    emitMarked(run, { enabled: false });
    emitMarked(run, { enabled: true, marker: "on" });
  },
  { resolved: (_args, command) => ({ command, args: [] }) },
);
process.exit(status);
