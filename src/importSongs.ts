// File → Import: music files already on this PC join the library where they
// are. src-tauri/src/import.rs does the work.

import { open } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import { nav } from "./nav";
import { notify } from "./notice";

const KINDS = ["mp3", "flac", "m4a", "aac", "ogg", "oga", "opus", "wav", "aiff", "aif", "ape", "wv", "mpc"];
const songs = (n: number) => `${n.toLocaleString()} song${n === 1 ? "" : "s"}`;

let running = false;

listen<{ done: number; total: number }>("import-progress", (e) => notify(`Reading your music: ${e.payload.done.toLocaleString()} of ${e.payload.total.toLocaleString()}…`));

/** Ask for files, or for folders with everything in them, and import them. */
export async function importSongs(folder: boolean) {
  if (running) return notify("Already importing songs");
  running = true;
  try {
    const picked: string | string[] | null = folder
      ? await open({ directory: true, multiple: true, title: "Choose a folder of music" })
      : // The Linux dialog tells capitals apart.
        await open({ multiple: true, title: "Choose songs", filters: [{ name: "Music", extensions: [...KINDS, ...KINDS.map((k) => k.toUpperCase())] }] });
    const paths = picked === null ? [] : [picked].flat();
    if (!paths.length) return;
    notify("Reading your music…");
    const r = await api.importSongs(paths);
    const parts = [
      r.added && `${songs(r.added)} added`,
      r.linked && `${songs(r.linked)} of your library now ${r.linked === 1 ? "plays" : "play"} from this PC`,
      r.already && `${r.already.toLocaleString()} already there`,
      r.unreadable && `${r.unreadable.toLocaleString()} couldn't be read`,
    ].filter(Boolean);
    window.dispatchEvent(new CustomEvent("downtify-library-changed"));
    // The newest songs come first there.
    if (r.added) nav.push({ section: "tracks", scope: {}, search: "" });
    notify(parts.length ? parts.join(" · ") : "No music found there");
  } catch (e) {
    notify(`Couldn't import: ${e}`);
  } finally {
    running = false;
  }
}
