// What the server is downloading from the internet, for the Downloads menu
// and page: its queue, read every few seconds while someone looks at it and
// now and then otherwise.

import { useEffect, useSyncExternalStore } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api } from "./api";
import { OnlineSong, discoverApi, songArtist } from "./discover";
import { useDownloads } from "./downloads";

export type JobState = "downloading" | "queued" | "done" | "error";

export interface ServerJob {
  id: string;
  song: OnlineSong;
  title: string;
  artist: string;
  cover: string;
  state: JobState;
  /** 0 to 100. */
  progress: number;
  /** Why it failed. */
  message: string;
  /** Place among the songs still to come, from 1. */
  position: number;
  file: string;
  /** When it finished or failed (unix seconds); 0 if not known. */
  at: number;
}

interface Row {
  song?: OnlineSong;
  status?: string;
  progress?: number;
  message?: string;
  position?: number | null;
  filename?: string | null;
}

export interface ServerQueue {
  jobs: ServerJob[];
  /** Why the list can't be read. */
  error: string;
  /** The list was read at least once. */
  ready: boolean;
}

// The server doesn't say when a song finished: noted here when the app sees
// it, else the time the song joined the library.
const KEY = "downtify.serverDownloads";
let times: Record<string, number> = {};
try {
  times = JSON.parse(localStorage.getItem(KEY) || "{}");
} catch {
  /* start over */
}

let state: ServerQueue = { jobs: [], error: "", ready: false };
const listeners = new Set<() => void>();
let watchers = 0;
let online = false;
let timer: ReturnType<typeof setTimeout> | undefined;
let reading = false;
let syncedAt = 0;

const waits = (j: ServerJob) => j.state === "downloading" || j.state === "queued";

function publish(next: Partial<ServerQueue>) {
  state = { ...state, ...next };
  for (const l of listeners) l();
}

function schedule(ms?: number) {
  clearTimeout(timer);
  if (!online) return;
  const active = state.jobs.some(waits);
  const usual = watchers ? (active ? 2_000 : 8_000) : active ? 10_000 : 60_000;
  timer = setTimeout(look, ms ?? usual);
}

async function look() {
  if (reading) return;
  // Nobody sees a hidden window; the next look tells the rest.
  if (document.hidden && !watchers && !state.jobs.some(waits)) return schedule();
  reading = true;
  try {
    const rows = await discoverApi<Row[]>("GET", "/api/queue");
    const before = new Map(state.jobs.map((j) => [j.id, j]));
    const now = Math.floor(Date.now() / 1000);
    let arrived = 0;
    const jobs = (Array.isArray(rows) ? rows : []).filter((r) => r.song).map((r): ServerJob => {
      const song = r.song!;
      const id = String(song.song_id || song.url || song.name);
      const known: JobState[] = ["downloading", "queued", "done", "error"];
      const s = known.find((k) => k === r.status) ?? "queued";
      const was = before.get(id);
      if (s === "downloading" || s === "queued") delete times[id];
      else if (was && waits(was)) {
        times[id] = now;
        if (s === "done") arrived++;
      }
      return {
        id,
        song,
        title: song.name || id,
        artist: songArtist(song),
        cover: song.cover_url || "",
        state: s,
        progress: s === "done" ? 100 : Math.max(0, Math.min(100, Number(r.progress) || 0)),
        message: s === "error" ? (r.message || "").replace(/^Error: /, "") : "",
        position: r.position ?? 0,
        file: r.filename || "",
        at: times[id] ?? 0,
      };
    });
    const here = new Set(jobs.map((j) => j.id));
    for (const id of Object.keys(times)) if (!here.has(id)) delete times[id];
    save();
    publish({ jobs, error: "", ready: true });
    if (watchers) findTimes(jobs);
    // Songs that arrived show up in the library after a sync.
    const more = jobs.some(waits);
    if (arrived && (!more || Date.now() - syncedAt > 20_000)) {
      syncedAt = Date.now();
      window.dispatchEvent(new CustomEvent("downtify-sync-request"));
    }
  } catch (e) {
    publish({ error: String(e), ready: true });
  } finally {
    reading = false;
    schedule();
  }
}

function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify(times));
  } catch {
    /* fine */
  }
}

/** Songs finished while the app wasn't looking: when they joined the library. */
let finding = false;
/** When each was looked for: a song may join the library a little later. */
const lookedAt = new Map<string, number>();
async function findTimes(jobs: ServerJob[]) {
  const now = Date.now();
  const unknown = jobs.filter((j) => j.state === "done" && j.file && !times[j.id] && now - (lookedAt.get(j.id) ?? 0) > 30_000);
  if (finding || !unknown.length) return;
  finding = true;
  try {
    for (const j of unknown) {
      lookedAt.set(j.id, now);
      const added = (await api.trackForFile(j.file).catch(() => null))?.added;
      if (added) times[j.id] = added;
    }
    save();
    publish({ jobs: state.jobs.map((j) => (j.at || !times[j.id] ? j : { ...j, at: times[j.id] })) });
  } finally {
    finding = false;
  }
}

/** Told by App when the server comes and goes. */
export function setQueueOnline(on: boolean) {
  if (online === on) return;
  online = on;
  if (on) schedule(1_000);
  else clearTimeout(timer);
}

/** The app just asked the server for songs: they are in its queue shortly. */
export const lookSoon = () => schedule(1_500);

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
};

/** `watching`: the list is on screen, keep it fresh. */
export function useServerQueue(watching: boolean): ServerQueue {
  useEffect(() => {
    if (!watching) return;
    watchers++;
    schedule(0);
    return () => {
      watchers--;
    };
  }, [watching]);
  return useSyncExternalStore(subscribe, () => state);
}

/** Songs on their way, to the server and to this PC. */
export function useActiveDownloads(): number {
  const server = useSyncExternalStore(subscribe, () => state.jobs.filter(waits).length);
  const local = useDownloads();
  return server + local.filter((p) => p.status === "queued" || p.status === "downloading").length;
}

/** Ask again for a song that failed. */
export async function retryJob(j: ServerJob) {
  await discoverApi("POST", "/api/download/batch", { songs: [j.song], generate_m3u: false });
  schedule(300);
}

/** Take a waiting song off the list (needs the sign-in). */
export async function cancelJob(j: ServerJob) {
  await invoke<number>("cancel_downloads", { songIds: [j.id] });
  schedule(300);
}

/** Take the finished ones off the list (needs the sign-in). */
export async function clearDone() {
  await invoke<number>("clear_server_downloads");
  schedule(300);
}
