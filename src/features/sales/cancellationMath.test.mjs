import assert from "node:assert/strict";
import test from "node:test";

import { calculateCancellationAmounts } from "./cancellationMath.ts";

test("cancellation preview matches full, partial and unpaid sales", () => {
  assert.deepEqual(calculateCancellationAmounts(5000, 5000), { refund: 5000, cancelledDebt: 0 });
  assert.deepEqual(calculateCancellationAmounts(5000, 2000), { refund: 2000, cancelledDebt: 3000 });
  assert.deepEqual(calculateCancellationAmounts(5000, 0), { refund: 0, cancelledDebt: 5000 });
});

test("cancellation preview rejects invalid monetary values", () => {
  assert.throws(() => calculateCancellationAmounts(100.5, 10), RangeError);
  assert.throws(() => calculateCancellationAmounts(100, -1), RangeError);
});
