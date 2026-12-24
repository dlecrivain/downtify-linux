// The desktop's media controls on Linux: keyboard media keys, the media popup
// and the lock screen. WebKitGTK publishes navigator.mediaSession over MPRIS,
// so the player only has to describe the song and answer the buttons. On
// Windows the native bridge in smtc.rs does this.
import { Track, playerApi } from "./api";
import { isLinux } from "./platform";

export interface MediaActions {
  play(): void;
  pause(): void;
  next(): void;
  previous(): void;
  seek(seconds: number): void;
}

const session = isLinux ? navigator.mediaSession : undefined;

export function connectMediaSession(actions: MediaActions) {
  if (!session) return;
  session.setActionHandler("play", () => actions.play());
  session.setActionHandler("pause", () => actions.pause());
  session.setActionHandler("stop", () => actions.pause());
  session.setActionHandler("nexttrack", () => actions.next());
  session.setActionHandler("previoustrack", () => actions.previous());
  session.setActionHandler("seekto", (d) => d.seekTime !== undefined && actions.seek(d.seekTime));
}

/** The current song's cover, at an address the desktop can open itself. */
let cover = { id: "", url: "" };
let shown = "";

function show(track: Track) {
  const url = track.online ? track.online.cover : cover.id === track.id ? cover.url : "";
  // This runs every few seconds; the same song would only reload its cover.
  if (shown === `${track.id} ${url}`) return;
  shown = `${track.id} ${url}`;
  session!.metadata = new MediaMetadata({
    title: track.title,
    artist: track.artist,
    album: track.album,
    artwork: url ? [{ src: url }] : [],
  });
}

export function describeMedia(track: Track | null, status: "playing" | "paused" | "stopped") {
  if (!session) return;
  if (!track || status === "stopped") {
    shown = "";
    session.metadata = null;
    session.playbackState = "none";
    return;
  }
  session.playbackState = status;
  show(track);
  if (track.online || cover.id === track.id) return;
  const asked = { id: track.id, url: "" };
  cover = asked;
  playerApi
    .coverAddress(track.id)
    .then((url) => {
      asked.url = url;
      if (cover === asked && shown.startsWith(`${track.id} `)) show(track);
    })
    .catch(() => {});
}
