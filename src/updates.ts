// Update state shared by the Settings dot and the About page.
import { useSyncExternalStore } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isWindows } from "./platform";

export interface Release {
  tag: string;
  version: string;
  name: string;
  notes: string;
  published_at: string;
  prerelease: boolean;
  installer_url: string;
  installer_name: string;
  installer_size: number;
  digest: string;
  html_url: string;
}

export interface UpdateState {
  current: string;
  /** How this copy is updated: by its installer (Windows), by the system's
   *  package manager, by snapd alone, or by hand from the download page. */
  method: "installer" | "package" | "snap" | "page";
  newer: Release[];
  checking: boolean;
  checkedAt: number;
  error: string;
  /** The last installation did not work: offer the download page. */
  failed: boolean;
  progress: { stage: string; received: number; total: number; message: string } | null;
}

let state: UpdateState = { current: "", method: isWindows ? "installer" : "page", newer: [], checking: false, checkedAt: 0, error: "", failed: false, progress: null };
const listeners = new Set<() => void>();
function set(patch: Partial<UpdateState>) {
  state = { ...state, ...patch };
  for (const l of listeners) l();
}

export async function checkForUpdates() {
  if (state.checking) return;
  set({ checking: true, error: "", failed: false });
  try {
    const r = await invoke<Pick<UpdateState, "current" | "method" | "newer">>("check_updates");
    set({ ...r, checkedAt: Date.now() });
  } catch (e) {
    set({ error: String(e) });
  } finally {
    set({ checking: false });
  }
}

export async function openDownloadPage(release: Release) {
  await openUrl(release.html_url).catch((e) => set({ error: String(e) }));
}

export async function installUpdate(release: Release) {
  if (state.method === "page") return openDownloadPage(release);
  set({ error: "", failed: false, progress: { stage: "downloading", received: 0, total: release.installer_size, message: "Starting" } });
  try {
    await invoke("install_update", { release });
  } catch (e) {
    set({ error: String(e), failed: true, progress: null });
  }
}

listen<UpdateState["progress"]>("update-progress", (e) => set({ progress: e.payload }));

// Known even when GitHub doesn't answer.
getVersion()
  .then((current) => set({ current }))
  .catch(() => {});

// Check shortly after start and every six hours.
setTimeout(checkForUpdates, 8000);
setInterval(checkForUpdates, 6 * 60 * 60 * 1000);

export function useUpdates(): UpdateState {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => {
        listeners.delete(l);
      };
    },
    () => state,
  );
}

export function fmtMb(n: number) {
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
