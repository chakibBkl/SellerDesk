import test from "node:test";
import assert from "node:assert/strict";
import { createProductPhotoObjectUrl } from "./productPhotoUrls.ts";

test("missing and empty photos use the existing placeholder path", () => {
  assert.equal(createProductPhotoObjectUrl(null), null);
  assert.equal(createProductPhotoObjectUrl({ mimeType: "image/png", data: [] }), null);
});

test("unsupported image mime types fail gracefully", () => {
  assert.equal(createProductPhotoObjectUrl({ mimeType: "text/html", data: [60, 104, 49, 62] }), null);
});

test("supported product photos become browser object URLs", () => {
  const url = createProductPhotoObjectUrl({
    mimeType: "image/png",
    data: [137, 80, 78, 71, 13, 10, 26, 10],
  });
  assert.equal(typeof url, "string");
  assert.match(url, /^blob:/);
  URL.revokeObjectURL(url);
});
