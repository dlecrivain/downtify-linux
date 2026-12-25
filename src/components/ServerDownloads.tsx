import { useState } from "react";
import { notify } from "../notice";
import { JobState, ServerJob, cancelJob, clearDone, retryJob, useServerQueue } from "../serverQueue";
import { DownloadState } from "./DownloadState";

const ORDER: JobState[] = ["downloading", "queued", "error", "done"];
/** A big playlist would make a very long page. */
const SHOWN = 30;

/** What the server downloads from the internet, as its web page shows it. */
export function ServerDownloads({ online, only }: { online: boolean; only: JobState | "all" }) {
  const { jobs, error, ready } = useServerQueue(true);
  const [all, setAll] = useState(false);
  const [busy, setBusy] = useState("");
  const count = (s: JobState) => jobs.filter((j) => j.state === s).length;
  // The server lists the oldest first; what finished last is what one looks for.
  const rows = jobs
    .map((j, i) => ({ j, i }))
    .filter(({ j }) => only === "all" || j.state === only)
    .sort((a, b) => ORDER.indexOf(a.j.state) - ORDER.indexOf(b.j.state) || a.j.position - b.j.position || b.j.at - a.j.at || b.i - a.i)
    .map(({ j }) => j);
  const done = count("done");

  async function run(id: string, action: () => Promise<void>) {
    setBusy(id);
    try {
      await action();
    } catch (e) {
      notify(String(e));
    } finally {
      setBusy("");
    }
  }

  return (
    <section className="server-dl">
      <h3>
        On the server
        <small>
          {count("downloading")} downloading · {count("queued")} waiting
        </small>
        <span className="dl-head-btns">
          {done > 0 && (
            <button className="small ghost" disabled={!online || busy === "*"} onClick={() => run("*", clearDone)} title="Take the finished songs off the server's list. The songs stay in your library">
              Clear finished ({done})
            </button>
          )}
        </span>
      </h3>
      {rows.length > 0 && !online && <div className="hint">The server is unreachable. This is what it was doing before.</div>}
      {rows.length === 0 ? (
        <div className="hint">
          {!online
            ? "The server is unreachable."
            : error
              ? `The server's list can't be read: ${error}`
              : !ready
                ? "Reading the list…"
                : jobs.length
                  ? "None of these."
                  : "Nothing lately. Songs you ask for by link or in Discover are downloaded by the server first and show up here."}
        </div>
      ) : (
        <ul className="dl-list">
          {(all ? rows : rows.slice(0, SHOWN)).map((j) => (
            <Row key={j.id} j={j} busy={!online || busy === j.id} run={run} />
          ))}
        </ul>
      )}
      {!all && rows.length > SHOWN && (
        <button className="link" onClick={() => setAll(true)}>
          Show all {rows.length}
        </button>
      )}
    </section>
  );
}

function Row({ j, busy, run }: { j: ServerJob; busy: boolean; run: (id: string, action: () => Promise<void>) => void }) {
  return (
    <li className={j.state === "error" ? "error" : ""}>
      <div className="dl-row">
        {j.cover ? <img className="row-art" src={j.cover} alt="" loading="lazy" /> : <div className="row-art">♫</div>}
        <div className="dl-meta">
          <span className="dl-title">{j.title}</span>
          <span className="dl-sub" title={j.message || undefined}>
            {j.message || j.artist}
          </span>
        </div>
        <DownloadState state={j.state} progress={j.progress} position={j.position} at={j.at} />
        <span className="dl-act">
          {j.state === "error" && (
            <button className="small" disabled={busy} onClick={() => run(j.id, () => retryJob(j))}>
              Retry
            </button>
          )}
          {j.state === "queued" && (
            <button className="icon" disabled={busy} title="Don't download this one" onClick={() => run(j.id, () => cancelJob(j))}>
              ✕
            </button>
          )}
        </span>
      </div>
      {j.state === "downloading" && (
        <div className="dl-bar">
          <div className="dl-bar-fill" style={{ width: `${j.progress}%` }} />
        </div>
      )}
    </li>
  );
}
