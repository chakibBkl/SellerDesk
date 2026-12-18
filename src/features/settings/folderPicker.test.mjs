import test from "node:test";
import assert from "node:assert/strict";

import { browseForFolder } from "./folderPicker.ts";

test("folder picker cancellation leaves the current path unchanged", async () => {
  let currentPath = "C:\\Backups\\Existing";
  const errors = [];

  await browseForFolder(async () => null, path => { currentPath = path; }, error => errors.push(error));

  assert.equal(currentPath, "C:\\Backups\\Existing");
  assert.deepEqual(errors, []);
});

test("folder picker stores a selected absolute path", async () => {
  let currentPath = "";

  await browseForFolder(async () => "C:\\Backups\\SellerDesk", path => { currentPath = path; }, () => {});

  assert.equal(currentPath, "C:\\Backups\\SellerDesk");
});

test("folder picker reports errors without throwing", async () => {
  let errorMessage = "";

  await browseForFolder(async () => { throw new Error("Picker unavailable"); }, () => {}, message => { errorMessage = message; });

  assert.equal(errorMessage, "Picker unavailable");
});
