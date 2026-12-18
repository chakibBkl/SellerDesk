import assert from "node:assert/strict";
import test from "node:test";

import { calculatePurchaseTotal, calculateRemainingDebt, isValidInitialPayment } from "./purchaseMath.ts";

test("customer purchase total and remaining debt use entered line prices", () => {
  const total = calculatePurchaseTotal([
    { quantity: 2, unitPrice: 2500 },
    { quantity: 1, unitPrice: 1500 },
  ]);

  assert.equal(total, 6500);
  assert.equal(calculateRemainingDebt(total, 4000), 2500);
});

test("full and zero initial payments produce correct remaining debt", () => {
  assert.equal(calculateRemainingDebt(6500, 6500), 0);
  assert.equal(calculateRemainingDebt(6500, 0), 6500);
});

test("full payment, partial payment, and zero payment are valid, but overpayment is rejected", () => {
  assert.equal(isValidInitialPayment(6500, 6500), true);
  assert.equal(isValidInitialPayment(6500, 4000), true);
  assert.equal(isValidInitialPayment(6500, 0), true);
  assert.equal(isValidInitialPayment(6500, -1), false);
  assert.equal(isValidInitialPayment(6500, 6501), false);
  assert.equal(isValidInitialPayment(6500, 1.5), false);
});
