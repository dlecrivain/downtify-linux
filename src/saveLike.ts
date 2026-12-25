// The heart on a song from outside the library: ask the server to download
// it, then like it as soon as it shows up in the library after a sync.
// Pending saves survive a restart (localStorage) and expire after a week.

import { useSyncExternalStore } from "react";
import { Track, playerApi } from "./api";
import { OnlineSong, invalidateLibraryIndex, libraryIndex, requestDownload, songKey } from "./discover";
import { likeBus } from "./likeBus";
import { notify } from "./notice";
import { player } from "./player/store";
import { lookSoon } from "./serverQueue";

type State = "saving" | "waiting" | "liked" | "failed";
interface Pending {
  key: string;
  title: string;
  artist: string;
  at: number;
  state: State;
  error?: string;
}

const KEY = "downtify.pendingLikes";
const WEEK = 7 * 24 * 3600 * 1000;

function load(): Record<string, Pending> {
  try {
    const all = JSON.parse(localStorage.getItem(KEY) || "{}") as Record<string, Pending>;
    const now = Date.now();
    const keep = Object.values(all).filter((p) => now - p.at <= WEEK && p.state !== "liked");
    // The key is worked out again: how titles are compared can change between versions.
    return Object.fromEntries(keep.map((p) => [p, songKey(p.title, p.artist)] as const).map(([p, key]) => [key, { ...p, key }]));
  } catch {
    return {};
  }
}

let pending: Record<string, Pending> = load();
const listeners = new Set<() => void>();
function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify(pending));
  } catch {
    /* fine */
  }
  pending = { ...pending };
  for (const l of listeners) l();
}

/** Ask the app to sync (App listens and runs its normal sync). */
function requestSync() {
  window.dispatchEvent(new CustomEvent("downtify-sync-request"));
}

/** A song the server was still downloading when the request ran out of time
 *  is looked for again after this long. */
const LOOK_AGAIN_MS = 60_000;

/** Have the server download an online song. Only then can it go to a playlist
 *  or to this PC. False: the server is still downloading it. */
export async function addToLibrary(t: Track): Promise<boolean> {
  lookSoon();
  const arrived = await requestDownload(t.online!.song as OnlineSong);
  if (arrived) requestSync();
  else setTimeout(requestSync, LOOK_AGAIN_MS);
  return arrived;
}

/** The same from a menu, telling how it goes. False: the server refused. */
export async function addToLibraryAndSay(t: Track): Promise<boolean> {
  notify(`Adding "${t.title}" to your library on the server`);
  try {
    const arrived = await addToLibrary(t);
    notify(arrived ? `"${t.title}" is in your library` : `Still downloading "${t.title}" on the server. It shows up in your library when it's done.`);
    return true;
  } catch (e) {
    notify(`Couldn't add "${t.title}": ${e}`);
    return false;
  }
}

/** Heart pressed on an online song. */
export async function saveAndLike(t: Track): Promise<void> {
  if (!t.online) return;
  const key = songKey(t.title, t.artist);
  if (pending[key] && pending[key].state !== "failed") return;
  pending[key] = { key, title: t.title, artist: t.artist, at: Date.now(), state: "saving" };
  save();
  try {
    await addToLibrary(t);
    // A sync in the meantime may have found and liked it already.
    if (pending[key]?.state === "saving") pending[key] = { ...pending[key], state: "waiting" };
  } catch (e) {
    pending[key] = { ...pending[key], state: "failed", error: String(e) };
  }
  save();
}

/** After every sync: like whatever has arrived. Returns how many were liked. */
export async function resolvePendingLikes(): Promise<number> {
  const waiting = Object.values(pending).filter((p) => p.state === "waiting" || p.state === "saving");
  if (!waiting.length) return 0;
  invalidateLibraryIndex();
  const idx = await libraryIndex();
  let n = 0;
  for (const p of waiting) {
    const local = idx.get(p.key);
    if (!local) continue;
    try {
      const liked = await playerApi.setLike(local.id, true);
      likeBus.emit(local.id, liked);
      player.replaceOnline(p.key, { ...local, liked });
      pending[p.key] = { ...p, state: "liked" };
      n++;
    } catch {
      /* try again next sync */
    }
  }
  if (n) save();
  return n;
}

/** After a sync: songs playing or queued as streams that are now in the
 *  library switch to the library copy. */
export async function adoptLibraryCopies(): Promise<void> {
  const snap = player.getSnapshot();
  const online = [snap.current, ...snap.queue].filter((t): t is Track => !!t && !!t.online);
  if (!online.length) return;
  const idx = await libraryIndex();
  for (const t of online) {
    const key = songKey(t.title, t.artist);
    const local = idx.get(key);
    if (local) player.replaceOnline(key, local);
  }
}

/** When the newest still-waiting save was asked for (0 if none). */
export const newestWaiting = () =>
  Math.max(0, ...Object.values(pending).filter((p) => p.state === "waiting" || p.state === "saving").map((p) => p.at));

export const hasWaiting = () => Object.values(pending).some((p) => p.state === "waiting" || p.state === "saving");

/** The save state of an online song, for the heart. */
export function usePendingLike(t: Track | null | undefined): Pending | undefined {
  const all = useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => {
        listeners.delete(l);
      };
    },
    () => pending,
  );
  if (!t || !t.online) return undefined;
  return all[songKey(t.title, t.artist)];
}
