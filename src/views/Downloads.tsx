import { useEffect, useMemo, useRef, useState } from "react";
import { Track, api, fmtDay } from "../api";
import { DownloadState } from "../components/DownloadState";
import { ServerDownloads } from "../components/ServerDownloads";
import { clearFinished, downloadsApi, localBus, useDownloads } from "../downloads";
import { JobState, useServerQueue } from "../serverQueue";

/** When a song came to this PC. */
const since = (t: Track) => t.downloaded_at || (t.imported ? t.added : 0);

export type RowMark = (t: Track) => { className: string; pct?: number } | undefined;

type Only = JobState | "all";
const FILTERS: [Only, string][] = [
  ["all", "All"],
  ["downloading", "In progress"],
  ["queued", "Waiting"],
  ["done", "Finished"],
  ["error", "Failed"],
];

/**
 * Downloads: what the server fetches from the internet, then the songs of this PC
 * with where each stands and since when.
 *
 * On this PC: one song list. Songs still downloading sit at the top with a progress bar
 * across the row; songs that just finished stay highlighted until "Clear finished".
 * Failed downloads (and any song not in the library index) keep a small list above.
 */
export function Downloads({ online, renderTable }: { online: boolean; renderTable: (tracks: Track[], rowMark: RowMark, rowState: (t: Track) => JSX.Element) => JSX.Element }) {
  const all = useDownloads();
  const server = useServerQueue(true);
  const [only, setOnly] = useState<Only>("all");
  const [local, setLocal] = useState<Track[]>([]);
  // Rows for songs not on this PC yet, kept once loaded so a row never blinks out while its
  // state changes (queued -> downloading -> done -> listed as on this PC).
  const [known, setKnown] = useState<Map<string, Track>>(new Map());
  // Songs the library index doesn't have (no row possible); they stay in the small list.
  const [unknown, setUnknown] = useState<Set<string>>(new Set());

  const load = () => api.listTracks({ local_only: true, limit: 20000 }).then((l) => setLocal(l.sort((a, b) => since(b) - since(a)))).catch(() => {});
  useEffect(() => {
    load();
  }, []);
  // A download landing (or a sync since) may have brought in songs we couldn't find before: look again.
  useEffect(
    () =>
      localBus.on(() => {
        load();
        setUnknown((u) => (u.size ? new Set() : u));
      }),
    [],
  );

  const active = all.filter((p) => p.status === "downloading");
  const queued = all.filter((p) => p.status === "queued");
  const failed = all.filter((p) => p.status === "error");
  const finished = all.filter((p) => p.status === "done" || p.status === "cancelled");

  // Load rows for songs we haven't seen yet. Nothing shows for them until they arrive (no flash).
  const needKey = all
    .filter((p) => p.status !== "error" && p.status !== "cancelled" && !known.has(p.track_id) && !unknown.has(p.track_id))
    .map((p) => p.track_id)
    .join("\n");
  useEffect(() => {
    const ids = needKey ? needKey.split("\n") : [];
    if (!ids.length) return;
    let live = true;
    api
      .tracksByIds(ids)
      .then((list) => {
        if (!live) return;
        setKnown((m) => {
          const next = new Map(m);
          for (const t of list) next.set(t.id, t);
          return next;
        });
        const got = new Set(list.map((t) => t.id));
        const missingIds = ids.filter((id) => !got.has(id));
        if (missingIds.length) setUnknown((u) => new Set([...u, ...missingIds]));
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [needKey]);

  const byId = useMemo(() => new Map(all.map((p) => [p.track_id, p])), [all]);
  // The order songs finished in while this page was open, so the newest sits on top.
  const finishOrder = useRef<Map<string, number> | null>(null);
  if (finishOrder.current === null) finishOrder.current = new Map(all.filter((p) => p.status === "done").map((p) => [p.track_id, 0]));
  for (const p of all) if (p.status === "done" && !finishOrder.current.has(p.track_id)) finishOrder.current.set(p.track_id, finishOrder.current.size + 1);
  const finishedAt = (id: string) => finishOrder.current!.get(id) ?? 0;
  const rows = useMemo(() => {
    const localIds = new Set(local.map((t) => t.id));
    const rowOf = (id: string) => (localIds.has(id) ? undefined : known.get(id));
    const coming = [...active, ...queued].map((p) => rowOf(p.track_id)).filter((t): t is Track => !!t);
    // Just finished: those already listed as on this PC, plus any the list hasn't caught up with yet.
    const doneIds = all.filter((p) => p.status === "done").map((p) => p.track_id);
    const catching = doneIds.map(rowOf).filter((t): t is Track => !!t);
    const justDone = [...catching, ...local.filter((t) => byId.get(t.id)?.status === "done")].sort((a, b) => finishedAt(b.id) - finishedAt(a.id));
    const rest = local.filter((t) => byId.get(t.id)?.status !== "done");
    return [...coming, ...justDone, ...rest];
  }, [local, known, all, active, queued, byId]);
  const stateOf = (t: Track): JobState => {
    const s = byId.get(t.id)?.status;
    return s === "downloading" || s === "queued" ? s : "done";
  };
  const rowState = (t: Track) => {
    const p = byId.get(t.id);
    if (t.imported || (t.local_path && !t.downloaded_at && !p))
      return (
        <span className="dl-status">
          <span className="dl-pill">{t.imported ? "Imported" : "Found on this PC"}</span>
          {t.imported && <small>{fmtDay(t.added)}</small>}
        </span>
      );
    return <DownloadState state={stateOf(t)} progress={p?.total ? (p.received / p.total) * 100 : 0} at={p ? p.at : t.downloaded_at} />;
  };
  const rowMark: RowMark = (t) => {
    const p = byId.get(t.id);
    if (!p) return undefined;
    if (p.status === "downloading") return { className: "dlmark dlmark-active", pct: p.total > 0 ? Math.min(100, (p.received / p.total) * 100) : 0 };
    if (p.status === "queued") return { className: "dlmark dlmark-queued", pct: 0 };
    if (p.status === "done") return { className: "dlmark dlmark-done" };
    return undefined;
  };
  // The small list: failures, and songs the library index has no row for.
  const listed = all.filter((p) => p.status === "error" || ((p.status === "downloading" || p.status === "queued") && unknown.has(p.track_id)));
  const shown = only === "all" ? rows : rows.filter((t) => stateOf(t) === only);
  const count = (s: Only) => (s === "all" ? server.jobs.length + rows.length + listed.length : server.jobs.filter((j) => j.state === s).length + (s === "error" ? failed.length : rows.filter((t) => stateOf(t) === s).length));

  return (
    <div className="downloads">
      <div className="dl-filters" role="tablist">
        {FILTERS.map(([key, label]) => (
          <button key={key} role="tab" aria-selected={only === key} className={only === key ? "active" : ""} onClick={() => setOnly(key)}>
            {label} <small>{count(key).toLocaleString()}</small>
          </button>
        ))}
      </div>
      <ServerDownloads online={online} only={only} />

      {listed.length > 0 && (only === "all" || only === "error") && (
        <>
          <h3>
            {failed.length === listed.length ? "Not copied to this PC" : "Missing from this PC"}
            <small>{failed.length ? `${failed.length} failed` : ""}</small>
          </h3>
          <ul className="dl-list missing">
            {listed.map((p) => {
              const pct = p.total > 0 ? (p.received / p.total) * 100 : 0;
              return (
                <li key={p.track_id} className={p.status}>
                  <div className="dl-row">
                    <div className="dl-meta">
                      <span className="dl-title">{p.title || p.track_id}</span>
                      <span className="dl-sub">{p.status === "error" ? p.error : p.artist}</span>
                    </div>
                    <DownloadState state={p.status === "error" || p.status === "queued" ? p.status : "downloading"} progress={pct} at={p.at} />
                    {p.status === "error" ? (
                      <button className="small" onClick={() => downloadsApi.download([p.track_id]).catch(() => {})}>
                        Retry
                      </button>
                    ) : (
                      <button className="icon" title="Cancel" onClick={() => downloadsApi.cancel(p.track_id).catch(() => {})}>
                        ✕
                      </button>
                    )}
                  </div>
                  {p.status !== "error" && (
                    <div className="dl-bar">
                      <div className="dl-bar-fill" style={{ width: `${pct}%` }} />
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        </>
      )}

      <h3>
        On this PC
        <small>
          {local.length} {local.length === 1 ? "song" : "songs"}
          {active.length + queued.length > 0 && ` · ${active.length} downloading · ${queued.length} waiting`}
        </small>
        {/* Both buttons keep their place (hidden, not removed) so nothing slides while downloads run. */}
        <span className="dl-head-btns">
          <button
            className="small ghost"
            style={{ visibility: active.length + queued.length > 0 ? "visible" : "hidden" }}
            onClick={() => {
              for (const p of [...queued, ...active]) downloadsApi.cancel(p.track_id).catch(() => {});
            }}
          >
            Cancel all
          </button>
          <button
            className="small ghost dl-clear"
            style={{ visibility: finished.length > 0 ? "visible" : "hidden" }}
            onClick={clearFinished}
            title="Clear the finished entries from the activity list"
          >
            Clear finished ({finished.length})
          </button>
        </span>
      </h3>
      {shown.length === 0 && only !== "all" ? (
        <div className="hint">None of these.</div>
      ) : rows.length === 0 && listed.length === 0 ? (
        <div className="empty">Nothing downloaded yet. Use the download icon on a song, or right-click a playlist and choose "Sync to this PC".</div>
      ) : (
        renderTable(shown, rowMark, rowState)
      )}
    </div>
  );
}
