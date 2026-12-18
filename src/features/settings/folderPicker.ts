type FolderPicker = () => Promise<string | string[] | null>;

export async function browseForFolder(
  openPicker: FolderPicker,
  onSelected: (path: string) => void,
  onError: (message: string) => void,
) {
  try {
    const selectedPath = await openPicker();
    if (typeof selectedPath === "string" && selectedPath.length > 0) {
      onSelected(selectedPath);
    }
  } catch (reason) {
    onError(reason instanceof Error ? reason.message : String(reason));
  }
}
