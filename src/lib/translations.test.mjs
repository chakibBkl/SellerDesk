import assert from "node:assert/strict";
import test from "node:test";

import { directionForLanguage, messages } from "./translations.ts";

test("French and Arabic translation catalogs contain the same complete keys", () => {
  assert.deepEqual(Object.keys(messages.fr).sort(), Object.keys(messages.ar).sort());
  for (const catalog of Object.values(messages)) {
    for (const [key, value] of Object.entries(catalog)) {
      assert.equal(typeof value, "string", `${key} is a string`);
      assert.ok(value.trim().length > 0, `${key} is translated`);
    }
  }
});

test("language direction is LTR for French and RTL for Arabic", () => {
  assert.equal(directionForLanguage("fr"), "ltr");
  assert.equal(directionForLanguage("ar"), "rtl");
});
