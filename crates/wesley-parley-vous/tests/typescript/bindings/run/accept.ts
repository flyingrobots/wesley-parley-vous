// Reads what run_count.ts wrote and asks Parley-vous whether it accepts it: its doctor for the run,
// its own checker for the result line against the generated schema, and the generated reader.
import { readFileSync } from "node:fs";
import { checkRecord } from "parley-vous/write";
import { countResultSchema, readCountResult } from "./bindings.generated";

const root = process.env.PARLEY_VOUS_DIR;
if (!root) throw new Error("PARLEY_VOUS_DIR names the Parley-vous checkout");
const { doctor } = (await import(`${root}/scripts/doctor.ts`)) as {
  doctor: (input: { stdout: string; receipt: string }, schemasDir: string) => Array<Record<string, unknown>>;
};

const stdout = readFileSync(process.argv[2]!, "utf8");
const lines = stdout.split("\n").filter((l) => l !== "").map((l) => JSON.parse(l) as Record<string, unknown>);
const boot = lines[0] as { paths: { receipt: string } };
const receipt = readFileSync(boot.paths.receipt, "utf8");

const verdicts = doctor({ stdout, receipt }, `${root}/schemas`);
const summary = verdicts.find((v) => v.event === "doctor.summary");
const results = lines.filter((l) => (l._schema as { id: string }).id === "count.result");
const result = results[0];
const stale = result && { ...result, _schema: { id: "count.result", version: "2.0.0" } };

const report = {
  doctorPassed: summary?.passed === true,
  violations: verdicts.filter((v) => v.event === "doctor.violation"),
  oneResult: results.length === 1,
  checker: result ? checkRecord(result, countResultSchema) : null,
  read: result ? readCountResult(result) : null,
  staleRefused: stale ? readCountResult(stale) : null,
  line: result,
  eventKept: result?.event === "result",
};
console.log(JSON.stringify(report));
const ok =
  report.doctorPassed &&
  report.oneResult &&
  report.eventKept &&
  report.checker?.ok === true &&
  report.read?.ok === true &&
  report.staleRefused?.ok === false;
process.exit(ok ? 0 : 1);
