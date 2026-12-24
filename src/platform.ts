import { convertFileSrc } from "@tauri-apps/api/core";

// Tauri chooses the right scheme for the engine; only the placeholder is
// replaced so actual route slashes and existing query escapes are preserved.
export function mediaUrl(route: string): string {
  return convertFileSrc("__downtify_route__", "media").replace(/__downtify_route__$/, () => route);
}

export const isWindows = typeof navigator !== "undefined" && /\bWindows\b/.test(navigator.userAgent);
export const isLinux = typeof navigator !== "undefined" && /\bLinux\b/.test(navigator.userAgent);

/** What the desktop's file browser is called in buttons and menus. */
export const fileManager = isWindows ? "File Explorer" : "the file manager";

/** Where the source of this build lives. */
export const sourceUrl = isLinux ? "https://github.com/dlecrivain/downtify-linux" : "https://github.com/mrcool5556/downtify-windows";
