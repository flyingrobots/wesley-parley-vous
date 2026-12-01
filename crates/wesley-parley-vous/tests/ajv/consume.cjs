// An independent consumer of the schema bundle: Ajv2020 (JSON Schema 2020-12), given the bundle
// whole, resolves each message by its `$id` and validates lines against it.
//
// usage: NODE_PATH=<dir>/node_modules node consume.cjs <input.json>
// input: { bundle, ids: [message $id], cases: [{ id, value, valid }] }
// output: one JSON object on stdout, { resolved: { id: bool }, empty_object_valid: { id: bool },
// cases: [{ id, valid, expected }] }.
const fs = require("fs");
const Ajv2020 = require("ajv/dist/2020");

const input = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
// Formats are annotations here, as in the Rust consumer; strict mode off for the same reason.
const ajv = new Ajv2020({ strict: false, validateFormats: false, allErrors: true });
ajv.addSchema(input.bundle, "bundle");

const resolved = {};
const emptyObjectValid = {};
for (const id of input.ids) {
  const validate = ajv.getSchema(id);
  resolved[id] = typeof validate === "function";
  emptyObjectValid[id] = resolved[id] ? validate({}) : null;
}
const cases = input.cases.map(({ id, value, valid }) => {
  const validate = ajv.getSchema(id);
  return { id, valid: typeof validate === "function" ? validate(value) : null, expected: valid };
});
process.stdout.write(JSON.stringify({ resolved, empty_object_valid: emptyObjectValid, cases }));
