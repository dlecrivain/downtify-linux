import { fmtDay } from "../api";
import { JobState } from "../serverQueue";

/** Where a download stands: the same words on the server's side and on this
 *  PC's, in the Downloads menu and page. */
export function DownloadState({ state, progress, position, at }: { state: JobState; progress?: number; position?: number; at?: number }) {
  const text =
    state === "downloading"
      ? `Downloading ${Math.round(progress ?? 0)} %`
      : state === "queued"
        ? position
          ? `Waiting, no. ${position}`
          : "Waiting"
        : state === "error"
          ? "Failed"
          : "Finished";
  return (
    <span className="dl-status">
      <span className={`dl-pill ${state === "error" ? "failed" : state}`}>{text}</span>
      {!!at && <small>{fmtDay(at)}</small>}
    </span>
  );
}
