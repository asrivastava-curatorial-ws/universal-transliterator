/** Copies text with the clipboard plugin, falling back to the browser's clipboard. */
export async function copyText(text: string): Promise<void> {
  try {
    const { writeText } = await import('@tauri-apps/plugin-clipboard-manager');
    await writeText(text);
  } catch {
    await navigator.clipboard.writeText(text);
  }
}
