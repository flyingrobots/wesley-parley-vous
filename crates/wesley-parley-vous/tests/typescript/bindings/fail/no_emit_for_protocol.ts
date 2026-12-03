// A protocol message has a reader and no emit function: the writer owns its lines.
import { emitWarned } from "../wide/bindings.generated";

export const f = emitWarned;
