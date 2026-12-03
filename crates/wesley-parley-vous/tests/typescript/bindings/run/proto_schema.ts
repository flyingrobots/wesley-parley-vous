// Evaluates the generated schema and compares its own properties with the JSON document's, then
// asks the enum-event reader about lines.
import { readFileSync } from "node:fs";
import { oddSchema } from "../proto/bindings.generated";
import { readPhase } from "../wide/bindings.generated";

const json = JSON.parse(readFileSync(process.argv[2]!, "utf8")) as { properties: Record<string, unknown> };
const own = (o: object) => Object.getOwnPropertyNames(o);
const properties = (oddSchema as { properties: object }).properties;
const stamp = { id: "list.phase", version: "1.0.0" };
const report = {
  jsonKeys: own(json.properties),
  evaluatedKeys: own(properties),
  protoIsOwn: Object.hasOwn(properties, "__proto__"),
  phaseStarted: readPhase({ event: "started", _schema: stamp }).ok,
  phaseOutsideEnum: readPhase({ event: "other", _schema: stamp }),
  phaseMissing: readPhase({ _schema: stamp }).ok,
};
console.log(JSON.stringify(report));
