import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api } from "../api";
import { useDownloads } from "../downloads";
import { importSongs } from "../importSongs";
import { nav } from "../nav";
import { notify } from "../notice";
import { fileManager, sourceUrl } from "../platform";
import { JobState, useActiveDownloads, useServerQueue } from "../serverQueue";
import { checkForUpdates } from "../updates";
import { SETTINGS_TABS } from "../views/SettingsView";
import { MenuItem, MenuList } from "./ContextMenu";
import { DownloadState } from "./DownloadState";

const say = (e: unknown) => notify(String(e));
const settings = (tab: string) => nav.push({ section: "settings", scope: {}, search: "", tab });

/** File, Downloads, Settings and Help, under the title bar. */
export function MenuBar({ online, syncing, onSync, onShortcuts }: { online: boolean; syncing: boolean; onSync: () => void; onShortcuts: () => void }) {
  const [open, setOpen] = useState("");
  const bar = useRef<HTMLElement>(null);
  const close = () => setOpen("");

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => !bar.current?.contains(e.target as Node) && close();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("mousedown", onDown, true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("mousedown", onDown, true);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
    };
  }, [open]);

  const active = useActiveDownloads();

  const items: Record<string, MenuItem[]> = {
    File: [
      { label: "Import songs…", hint: "Ctrl+O", onClick: () => importSongs(false) },
      { label: "Import a folder…", hint: "Ctrl+Shift+O", onClick: () => importSongs(true) },
      { separator: true },
      { label: `Show the music folder in ${fileManager}`, onClick: () => api.openMusicFolder().catch(say) },
      { label: syncing ? "Syncing…" : "Sync with the server", disabled: !online || syncing, onClick: onSync },
      { separator: true },
      { label: "Quit", hint: "Ctrl+Q", onClick: () => invoke("quit_app").catch(say) },
    ],
    Settings: SETTINGS_TABS.filter(([tab]) => tab !== "about").map(([tab, label]) => ({ label, onClick: () => settings(tab) })),
    Help: [
      { label: "Keyboard shortcuts", hint: "?", onClick: onShortcuts },
      { label: "Report a problem", onClick: () => openUrl(`${sourceUrl}/issues`).catch(say) },
      { separator: true },
      {
        label: "Check for updates",
        onClick: () => {
          settings("about");
          checkForUpdates();
        },
      },
      { label: "About Downtify", onClick: () => settings("about") },
    ],
  };

  return (
    <nav className="menubar" ref={bar} role="menubar">
      {["File", "Downloads", "Settings", "Help"].map((name) => (
        <div key={name} className="menubar-item">
          <button
            className={open === name ? "active" : ""}
            aria-haspopup="menu"
            aria-expanded={open === name}
            // The list or field in use keeps the keyboard.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setOpen(open === name ? "" : name)}
            onMouseEnter={() => open && setOpen(name)}
          >
            {name}
            {name === "Downloads" && active > 0 && <small className="badge">{active}</small>}
          </button>
          {open === name && (
            <div className="ctx menubar-menu" onMouseDown={(e) => e.preventDefault()} onContextMenu={(e) => e.preventDefault()}>
              {name === "Downloads" ? <Latest online={online} onClose={close} /> : <MenuList items={items[name]} onClose={close} />}
            </div>
          )}
        </div>
      ))}
    </nav>
  );
}

interface Line {
  key: string;
  title: string;
  artist: string;
  where: string;
  state: JobState;
  progress: number;
  position: number;
  at: number;
  why: string;
}

const SHOWN = 8;
const ORDER: JobState[] = ["downloading", "queued", "error", "done"];

/** The Downloads menu: what comes in now and what came last. */
function Latest({ online, onClose }: { online: boolean; onClose: () => void }) {
  const server = useServerQueue(true);
  const local = useDownloads();
  const lines: Line[] = [
    ...server.jobs.map((j) => ({ ...j, key: `s${j.id}`, where: "on the server", why: j.message })),
    ...local
      .filter((p) => p.status !== "cancelled")
      .map((p) => ({
        key: `p${p.track_id}`,
        title: p.title || p.track_id,
        artist: p.artist,
        where: "to this PC",
        state: p.status as JobState,
        progress: p.total ? (p.received / p.total) * 100 : 0,
        position: 0,
        at: p.at,
        why: p.error,
      })),
  ].sort((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state) || a.position - b.position || b.at - a.at);
  const count = (s: JobState) => lines.filter((l) => l.state === s).length;
  const words: [JobState, string][] = [
    ["downloading", "in progress"],
    ["queued", "waiting"],
    ["done", "finished"],
    ["error", "failed"],
  ];
  const summary = words.filter(([s]) => count(s)).map(([s, word]) => `${count(s)} ${word}`);
  return (
    <div className="menubar-downloads">
      <div className="mdl-head">{summary.length ? summary.join(" · ") : !online ? "The server is unreachable" : server.ready ? "Nothing downloaded lately" : "Reading the list…"}</div>
      {summary.length > 0 && !online && <div className="mdl-note">The server is unreachable</div>}
      {server.error && online && <div className="mdl-note">The server's list can't be read: {server.error}</div>}
      {lines.slice(0, SHOWN).map((l) => (
        <div key={l.key} className="mdl-line" title={l.why || undefined}>
          <div className="mdl-text">
            <span className="mdl-title">{l.title}</span>
            <span className="mdl-sub">{l.why || [l.artist, l.where].filter(Boolean).join(" · ")}</span>
          </div>
          <DownloadState state={l.state} progress={l.progress} position={l.position} at={l.at} />
          {l.state === "downloading" && <span className="mdl-bar" style={{ width: `${l.progress}%` }} />}
        </div>
      ))}
      <button
        className="mdl-all"
        onClick={() => {
          nav.push({ section: "downloads", scope: {}, search: "" });
          onClose();
        }}
      >
        Show all downloads
      </button>
    </div>
  );
}
