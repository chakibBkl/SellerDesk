import test from "node:test";
import assert from "node:assert/strict";
import { addPurchaseLine, changePurchaseQuantity, removePurchaseLine } from "./purchaseCart.ts";

test("repeated product clicks increase internal quantity and preserve default price", () => {
  const first = addPurchaseLine([], 7, 4, 125);
  const second = addPurchaseLine(first, 7, 4, 125);
  assert.deepEqual(second, [{ productId: 7, quantity: 2, unitPrice: "125" }]);
});

test("product clicks stop at stock and removing a line removes its quantity", () => {
  const full = [{ productId: 7, quantity: 2, unitPrice: "125" }];
  assert.equal(addPurchaseLine(full, 7, 2, 125), full);
  assert.deepEqual(removePurchaseLine(full, 7), []);
});

test("quantity controls enforce a minimum of one and the current stock limit", () => {
  const lines = [{ productId: 7, quantity: 2, unitPrice: "125" }];
  assert.equal(changePurchaseQuantity(lines, 7, -1, 4)[0].quantity, 1);
  assert.equal(changePurchaseQuantity(lines, 7, 1, 2)[0].quantity, 2);
  assert.equal(changePurchaseQuantity(lines, 7, 1, 4)[0].quantity, 3);
});
