export const SIDEBAR_STORAGE_KEY = "sellerdesk.sidebar-expanded";

export function sidebarWidthClass(expanded: boolean): "w-[250px]" | "w-[72px]" {
  return expanded ? "w-[250px]" : "w-[72px]";
}

export function readSidebarExpanded(readValue: () => string | null): boolean {
  try {
    return readValue() !== "false";
  } catch {
    return true;
  }
}

export function persistSidebarExpanded(
  writeValue: (value: string) => void,
  expanded: boolean,
): void {
  try {
    writeValue(expanded ? "true" : "false");
  } catch {
    // The current session still works when storage is unavailable.
  }
}

export function shouldToggleSidebarShortcut(
  event: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey" | "defaultPrevented">,
  targetIsEditable: boolean,
): boolean {
  return (
    event.key.toLowerCase() === "b" &&
    event.ctrlKey &&
    !event.altKey &&
    !event.metaKey &&
    !event.shiftKey &&
    !event.defaultPrevented &&
    !targetIsEditable
  );
}

export function handleSidebarShortcut(
  event: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey" | "defaultPrevented" | "preventDefault">,
  targetIsEditable: boolean,
  toggle: () => void,
): boolean {
  if (!shouldToggleSidebarShortcut(event, targetIsEditable)) return false;
  event.preventDefault();
  toggle();
  return true;
}
