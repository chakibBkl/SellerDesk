import test from "node:test";
import assert from "node:assert/strict";
import { isValidCartonQuantity } from "./cartonQuantity.ts";

test("accepts positive whole carton quantities including one", () => {
  for (const quantity of ["1", "2", "10"]) assert.equal(isValidCartonQuantity(quantity), true);
});

test("rejects empty, zero, negative, fractional, and unsafe carton quantities", () => {
  for (const quantity of ["", "0", "-1", "1.001", "1.5", "9007199254740992"]) {
    assert.equal(isValidCartonQuantity(quantity), false, quantity);
  }
});
