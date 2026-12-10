import { convertFileSrc } from "@tauri-apps/api/core";

// Tauri chooses the right scheme for the engine; only the placeholder is
// replaced so actual route slashes and existing query escapes are preserved.
export function mediaUrl(route: string): string {
  return convertFileSrc("__downtify_route__", "media").replace(/__downtify_route__$/, () => route);
}

export const isWindows = typeof navigator !== "undefined" && /\bWindows\b/.test(navigator.userAgent);
export const isLinux = typeof navigator !== "undefined" && /\bLinux\b/.test(navigator.userAgent);