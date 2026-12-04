import type { Run } from "parley-vous/write";
import { emitBig, emitMarked, emitOptionalEnumEvent, readBig } from "../refs/bindings.generated";

export function handler(run: Run): void {
  // The caller decides whether the optional constant is there.
  emitMarked(run, { enabled: false });
  emitMarked(run, { enabled: true, marker: "on" });
  emitOptionalEnumEvent(run, { event: "a" });
  // An integer beyond 2^53 - 1 is a bigint, and so is what the reader returns for it.
  emitBig(run, { amount: 9007199254740993n, wide: 9007199254740993n, small: 3 });
  emitBig(run, { amount: 3, wide: 3, small: 100 });
  const read = readBig({});
  if (read.ok) {
    // The primitive, so bigint arithmetic works on it.
    const amount: number | bigint = read.value.amount;
    if (typeof amount === "bigint") void (amount + 1n);
    // An unbounded `Int` can be a bigint too; a bounded one is a number.
    const wide: number | bigint = read.value.wide;
    const small: number = read.value.small;
    void wide;
    void small;
  }
}
