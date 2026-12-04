// Every result `run_marked.ts` wrote validates against the schema the bindings generated, by
// Parley-vous's own checker, and the run passes its doctor.
import { readFileSync } from "node:fs";
import { checkRecord } from "parley-vous/write";
import { markedSchema } from "../refs/bindings.generated";

const root = process.env.PARLEY_VOUS_DIR;
if (!root) throw new Error("PARLEY_VOUS_DIR names the Parley-vous checkout");
const { doctor } = (await import(`${root}/scripts/doctor.ts`)) as {
  doctor: (input: { stdout: string; receipt: string }, schemasDir: string) => Array<Record<string, unknown>>;
};

const stdout = readFileSync(process.argv[2]!, "utf8");
const lines = stdout.split("\n").filter((l) => l !== "").map((l) => JSON.parse(l) as Record<string, unknown>);
const boot = lines[0] as { paths: { receipt: string } };
const receipt = readFileSync(boot.paths.receipt, "utf8");
const summary = doctor({ stdout, receipt }, `${root}/schemas`).find((v) => v.event === "doctor.summary");

const results = lines.filter((l) => (l._schema as { id: string }).id === "mark.result");
const checked = results.map((r) => ({ seq: r.seq, enabled: r.enabled, marker: r.marker, ok: checkRecord(r, markedSchema).ok }));
console.log(JSON.stringify({ doctorPassed: summary?.passed === true, checked }));
