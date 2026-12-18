import assert from "node:assert/strict";
import test from "node:test";

import { calculateDebtAfterPayment, createSubmissionLock, isValidDebtPayment } from "./debtPayment.ts";

test("full debt collection clears the current outstanding amount", () => {
  assert.equal(isValidDebtPayment(7800, 7800), true);
  assert.equal(calculateDebtAfterPayment(7800, 7800), 0);
});

test("partial debt collection keeps the unpaid balance", () => {
  assert.equal(isValidDebtPayment(7800, 3000), true);
  assert.equal(calculateDebtAfterPayment(7800, 3000), 4800);
});

test("debt collection rejects zero, negative, fractional, and over-balance payments", () => {
  assert.equal(isValidDebtPayment(7800, 0), false);
  assert.equal(isValidDebtPayment(7800, -1), false);
  assert.equal(isValidDebtPayment(7800, 1.5), false);
  assert.equal(isValidDebtPayment(7800, 7801), false);
});

test("submission lock prevents a duplicate request until released", () => {
  const lock = createSubmissionLock();
  assert.equal(lock.tryAcquire(), true);
  assert.equal(lock.tryAcquire(), false);
  lock.release();
  assert.equal(lock.tryAcquire(), true);
});
