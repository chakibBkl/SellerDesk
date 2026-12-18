import assert from "node:assert/strict";
import test from "node:test";

import {
  handleSidebarShortcut,
  persistSidebarExpanded,
  readSidebarExpanded,
  sidebarWidthClass,
  shouldToggleSidebarShortcut,
} from "./sidebar.ts";

test("sidebar preference defaults to expanded and restores both saved states", () => {
  assert.equal(sidebarWidthClass(true), "w-[250px]");
  assert.equal(sidebarWidthClass(false), "w-[72px]");
  assert.equal(readSidebarExpanded(() => null), true);
  assert.equal(readSidebarExpanded(() => "true"), true);
  assert.equal(readSidebarExpanded(() => "false"), false);

  let stored = null;
  persistSidebarExpanded((value) => { stored = value; }, false);
  assert.equal(stored, "false");
  assert.equal(readSidebarExpanded(() => stored), false);
  persistSidebarExpanded((value) => { stored = value; }, true);
  assert.equal(readSidebarExpanded(() => stored), true);
});

test("Ctrl+B toggles the sidebar outside editing controls only", () => {
  const baseEvent = {
    key: "b",
    ctrlKey: true,
    altKey: false,
    metaKey: false,
    shiftKey: false,
    defaultPrevented: false,
    preventDefault() { this.prevented = true; },
  };

  assert.equal(shouldToggleSidebarShortcut(baseEvent, false), true);
  assert.equal(shouldToggleSidebarShortcut(baseEvent, true), false);
  assert.equal(shouldToggleSidebarShortcut({ ...baseEvent, key: "B" }, false), true);
  assert.equal(shouldToggleSidebarShortcut({ ...baseEvent, ctrlKey: false }, false), false);
  assert.equal(shouldToggleSidebarShortcut({ ...baseEvent, altKey: true }, false), false);
  assert.equal(shouldToggleSidebarShortcut({ ...baseEvent, metaKey: true }, false), false);
  assert.equal(shouldToggleSidebarShortcut({ ...baseEvent, shiftKey: true }, false), false);
  assert.equal(shouldToggleSidebarShortcut({ ...baseEvent, defaultPrevented: true }, false), false);

  let toggleCount = 0;
  assert.equal(handleSidebarShortcut(baseEvent, false, () => { toggleCount += 1; }), true);
  assert.equal(baseEvent.prevented, true);
  assert.equal(toggleCount, 1);

  const editingEvent = { ...baseEvent, prevented: false };
  assert.equal(handleSidebarShortcut(editingEvent, true, () => { toggleCount += 1; }), false);
  assert.equal(editingEvent.prevented, false);
  assert.equal(toggleCount, 1);
});
