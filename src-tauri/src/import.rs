//! Add the user's own music files to the library, where they are: nothing is
//! copied, moved or changed. A file that is a song of the server only marks
//! that song as on this PC; the others become songs of this PC alone, since
//! the server has no way to receive them. They carry the `imported` flag.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, Tag};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};

use crate::scan::{first_artist, is_audio, norm, other_version, says_other_version, stem_keys, track_keys, variants, MAX_GAP_SECS};
use crate::{db, AppState};

const UNKNOWN_ARTIST: &str = "Unknown artist";
/// Cover files players look for next to the songs.
const FOLDER_COVERS: &[&str] = &["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "front.png"];

static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Default, Serialize)]
pub struct ImportResult {
    /// Music files found.
    pub files: usize,
    /// New songs of this PC.
    pub added: usize,
    /// Songs of the server now played from these files.
    pub linked: usize,
    /// Files whose song was on this PC already.
    pub already: usize,
    /// Files that are not readable music.
    pub unreadable: usize,
}

/// Import files and whole folders.
pub fn import(app: &AppHandle, chosen: Vec<String>) -> Result<ImportResult, String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Already importing songs".into());
    }
    // Cleared however the import ends, a panic included.
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
    let _done = Done;

    let state = app.state::<AppState>();
    let files = music_files(chosen.into_iter().map(PathBuf::from).collect());
    let mut result = ImportResult { files: files.len(), ..Default::default() };
    let known: HashSet<String> = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        db::local_files(&conn)?.into_iter().map(|(_, path)| path).collect()
    };

    // Reading takes the time (one file after the other, perhaps over a
    // network), so the library stays usable meanwhile.
    let mut songs = Vec::new();
    let mut told = Instant::now();
    for (i, path) in files.iter().enumerate() {
        if told.elapsed() > Duration::from_millis(400) {
            told = Instant::now();
            let _ = app.emit("import-progress", json!({ "done": i, "total": files.len() }));
        }
        match path.to_str() {
            Some(p) if known.contains(p) => result.already += 1,
            Some(_) => match read(path) {
                Some(song) => songs.push(song),
                None => result.unreadable += 1,
            },
            None => result.unreadable += 1,
        }
    }

    let linked = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let linked = store(&tx, songs, now(), &mut result)?;
        tx.commit().map_err(|e| e.to_string())?;
        linked
    };
    for (id, path) in linked {
        let _ = app.emit("download-done", json!({ "track_id": id, "local_path": path }));
    }
    Ok(result)
}

/// Write what was read. Returns the server's songs found: (id, file).
fn store(conn: &Connection, songs: Vec<Song>, now: i64, result: &mut ImportResult) -> Result<Vec<(String, String)>, String> {
    let server = ServerSongs::new(db::server_tracks(conn)?);
    let mut names = Names::new(conn)?;
    let mut linked = Vec::new();
    for song in songs {
        let path = song.path.to_string_lossy().into_owned();
        match server.find(&song) {
            Some(id) if db::local_path(conn, id).is_some() => result.already += 1,
            Some(id) => {
                db::set_found_file(conn, id, &path, song.size)?;
                linked.push((id.to_string(), path));
                result.linked += 1;
            }
            None => {
                let id = id_of("pc", &path);
                db::add_imported(conn, &names.row(&song, &id, now))?;
                db::set_found_file(conn, &id, &path, song.size)?;
                result.added += 1;
            }
        }
    }
    Ok(linked)
}

/// A song of the server that took the place of an imported one.
pub struct Replaced {
    pub imported: String,
    pub server: String,
    pub liked: bool,
}

/// After a sync: imported songs the server has in the meantime become the
/// server's, so that none is listed twice.
pub fn give_way(conn: &Connection) -> Result<Vec<Replaced>, String> {
    let imported = db::imported_songs(conn)?;
    if imported.is_empty() {
        return Ok(Vec::new());
    }
    let server = ServerSongs::new(db::server_tracks(conn)?);
    let mut out = Vec::new();
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    for t in imported {
        let text = |k: &str| t.row.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let Some(path) = t.local_path.clone() else { continue };
        let song = Song {
            path: PathBuf::from(&path),
            title: text("title"),
            artist: text("artist"),
            album: text("album"),
            secs: t.row.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0),
            size: t.row.get("size").and_then(|v| v.as_i64()).unwrap_or(0),
            ..Default::default()
        };
        if let Some(id) = server.find(&song) {
            db::replace_imported(&tx, &text("id"), id, &path, song.size)?;
            out.push(Replaced { imported: text("id"), server: id.to_string(), liked: t.liked });
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(out)
}

// ── Reading files ───────────────────────────────────────────────────────

#[derive(Debug, Default)]
struct Song {
    path: PathBuf,
    title: String,
    artist: String,
    album: String,
    album_artist: String,
    track: u32,
    year: String,
    secs: f64,
    kbps: u32,
    codec: &'static str,
    size: i64,
    cover: bool,
}

/// The music files among these files and in these folders, in order.
fn music_files(chosen: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, bool)> = chosen.into_iter().map(|p| (p, true)).collect();
    while let Some((path, chosen)) = stack.pop() {
        // Links are followed only when chosen themselves: one inside a folder
        // could lead back to it.
        let meta = if chosen { path.metadata() } else { path.symlink_metadata() };
        let Ok(meta) = meta else { continue };
        if meta.is_dir() {
            let Ok(entries) = std::fs::read_dir(&path) else { continue };
            stack.extend(entries.flatten().map(|e| e.path()).filter(|p| !hidden(p)).map(|p| (p, false)));
        } else if meta.is_file() && is_audio(&path) && !is_video(&path) {
            out.push(path);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn hidden(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// Songs are .m4a; an .mp4 in a folder of the user's is most likely a film.
fn is_video(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
}

fn read(path: &Path) -> Option<Song> {
    let file = Probe::open(path).ok()?.guess_file_type().ok()?.read().ok()?;
    let properties = file.properties();
    let tag = file.primary_tag().or_else(|| file.first_tag());
    let text = |value: Option<Cow<str>>| value.map(|v| v.trim().to_string()).unwrap_or_default();
    let (name_artist, name_title) = from_name(&path.file_stem()?.to_string_lossy());
    let title = text(tag.and_then(|t| t.title()));
    let artist = text(tag.and_then(|t| t.artist()));
    // The name is used whole or not at all: half of it would repeat the tag.
    let (title, artist) = match (title.is_empty(), artist.is_empty()) {
        (true, true) => (name_title, name_artist),
        (true, false) => (name_title, artist),
        (false, true) if norm(&name_title) == norm(&title) => (title, name_artist),
        _ => (title, artist),
    };
    let artist = if artist.is_empty() { UNKNOWN_ARTIST.to_string() } else { artist };
    let album_artist = text(tag.and_then(|t| t.get_string(ItemKey::AlbumArtist)).map(Cow::from));
    Some(Song {
        path: path.to_path_buf(),
        title,
        album: text(tag.and_then(|t| t.album())),
        album_artist: if album_artist.is_empty() { artist.clone() } else { album_artist },
        artist,
        track: tag.and_then(|t| t.track()).unwrap_or(0),
        year: tag.and_then(|t| t.date()).map(|d| d.year.to_string()).unwrap_or_default(),
        secs: properties.duration().as_secs_f64(),
        kbps: properties.audio_bitrate().or(properties.overall_bitrate()).unwrap_or(0),
        codec: codec(file.file_type()),
        size: path.metadata().map(|m| m.len() as i64).unwrap_or(0),
        cover: tag.is_some_and(|t| !t.pictures().is_empty()) || folder_cover(path).is_some(),
    })
}

/// Artist and title from a file name: "Artist - Title", with or without a
/// track number in front ("01 Title", "7. Title", but not "99 Luftballons").
fn from_name(stem: &str) -> (String, String) {
    let stem = if stem.contains(' ') { stem.to_string() } else { stem.replace('_', " ") };
    let digits = stem.chars().take_while(|c| c.is_ascii_digit()).count();
    let rest = stem[digits..].trim_start_matches([' ', '.', '-', '_']);
    let after = stem[digits..].trim_start();
    let numbered = (1..=3).contains(&digits) && !rest.is_empty() && (after.starts_with(['.', '-', '_']) || stem.starts_with('0'));
    let name = if numbered { rest } else { stem.as_str() };
    match name.split_once(" - ") {
        Some((artist, title)) if !title.trim().is_empty() => (artist.trim().to_string(), title.trim().to_string()),
        _ => (String::new(), name.trim().to_string()),
    }
}

/// The same names as the server uses.
fn codec(kind: FileType) -> &'static str {
    match kind {
        FileType::Mpeg => "mp3",
        FileType::Flac => "flac",
        FileType::Mp4 | FileType::Aac => "aac",
        FileType::Opus => "opus",
        FileType::Vorbis => "vorbis",
        FileType::Wav => "wav",
        FileType::Aiff => "aiff",
        FileType::Ape => "ape",
        FileType::WavPack => "wavpack",
        FileType::Mpc => "musepack",
        _ => "",
    }
}

fn folder_cover(song: &Path) -> Option<PathBuf> {
    let folder = song.parent()?;
    let named = |name: String| FOLDER_COVERS.contains(&name.to_lowercase().as_str());
    std::fs::read_dir(folder).ok()?.flatten().find(|e| named(e.file_name().to_string_lossy().into_owned())).map(|e| e.path())
}

/// The cover of a song: the picture in the file, or the one next to it.
pub fn cover_of(song: &Path) -> Option<Vec<u8>> {
    let options = ParseOptions::new().read_properties(false);
    let inside = Probe::open(song).ok()?.options(options).guess_file_type().ok()?.read().ok().and_then(|file| {
        let front = |t: &Tag| t.get_picture_type(PictureType::CoverFront).or_else(|| t.pictures().first()).map(|p| p.data().to_vec());
        file.primary_tag().or_else(|| file.first_tag()).and_then(front)
    });
    inside.or_else(|| std::fs::read(folder_cover(song)?).ok())
}

// ── Finding the server's own song ───────────────────────────────────────

/// The songs of the server by the names their files may have; the same rules
/// as the scan of the music folder (scan.rs), with tags as one more name.
struct ServerSongs {
    songs: Vec<db::MissingTrack>,
    by_name: HashMap<String, Vec<usize>>,
    by_title: HashMap<String, Vec<usize>>,
}

impl ServerSongs {
    fn new(songs: Vec<db::MissingTrack>) -> Self {
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_title: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, (_, title, artist, _, file)) in songs.iter().enumerate() {
            for key in track_keys(file, title, artist) {
                by_name.entry(key).or_default().push(i);
            }
            for key in variants(title) {
                by_title.entry(key).or_default().push(i);
            }
        }
        Self { songs, by_name, by_title }
    }

    fn find(&self, song: &Song) -> Option<&str> {
        let stem = song.path.file_stem()?.to_string_lossy().into_owned();
        let mut names = stem_keys(&stem);
        for artist in [song.artist.as_str(), first_artist(&song.artist)] {
            names.extend(variants(&format!("{artist} - {}", song.title)));
        }
        let place = format!(" {} ", norm(&song.path.to_string_lossy()));
        let by_name = names.iter().filter_map(|k| self.by_name.get(k)).flatten();
        // Just the title: only in a folder (or path) naming the artist.
        let by_title = names.iter().filter_map(|k| self.by_title.get(k)).flatten().filter(|i| {
            let artist = norm(first_artist(&self.songs[**i].2));
            !artist.is_empty() && place.contains(&format!(" {artist} "))
        });
        let said = norm(&format!("{} {}", song.title, song.album));
        by_name
            .chain(by_title)
            .filter_map(|i| {
                let (id, title, _, secs, file) = &self.songs[*i];
                let wanted = format!(" {} {} ", norm(title), norm(file));
                let gap = (secs - song.secs).abs();
                let same = *secs > 0.0 && gap <= MAX_GAP_SECS && !other_version(&song.path, &wanted) && !says_other_version(&said, &wanted);
                same.then_some((gap, id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id.as_str())
    }
}

// ── Library rows ────────────────────────────────────────────────────────

/// Artists and albums the library has: imported songs join them.
struct Names {
    artists: HashMap<String, String>,
    albums: HashMap<(String, String), String>,
}

impl Names {
    fn new(conn: &Connection) -> Result<Self, String> {
        let mut names = Self { artists: HashMap::new(), albums: HashMap::new() };
        for (artist_id, album_id, artist, album) in db::known_names(conn)? {
            if !artist_id.is_empty() {
                names.artists.insert(norm(&artist), artist_id);
            }
            if !album_id.is_empty() {
                names.albums.insert((norm(&artist), norm(&album)), album_id);
            }
        }
        Ok(names)
    }

    /// The fields the server gives for a song of its own.
    fn row(&mut self, song: &Song, id: &str, now: i64) -> serde_json::Value {
        let artist = norm(&song.album_artist);
        let album = norm(&song.album);
        let artist_id = self.artists.entry(artist.clone()).or_insert_with(|| id_of("pcartist", &artist)).clone();
        let album_id = match album.is_empty() {
            true => String::new(),
            false => {
                let new = id_of("pcalbum", &format!("{artist}\n{album}"));
                self.albums.entry((artist, album)).or_insert(new).clone()
            }
        };
        json!({
            "id": id,
            "file": "",
            "title": song.title,
            "artist": song.artist,
            "artists": [song.artist],
            "album": song.album,
            "album_artist": song.album_artist,
            "album_id": album_id,
            "artist_id": artist_id,
            "track_number": song.track,
            "year": song.year,
            "duration": song.secs,
            "codec": song.codec,
            "bitrate": song.kbps * 1000,
            "size": song.size,
            "added": now,
            "has_cover": song.cover,
            "playlists": [],
        })
    }
}

/// An id that stays the same when the same thing is imported again. Letters
/// and digits only, like the names of the cached covers.
fn id_of(kind: &str, what: &str) -> String {
    let hash = Sha256::digest(what.as_bytes());
    let hex: String = hash.iter().take(12).map(|b| format!("{b:02x}")).collect();
    format!("{kind}{hex}")
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(path: &str, artist: &str, title: &str, secs: f64) -> Song {
        Song {
            path: path.into(),
            title: title.into(),
            artist: artist.into(),
            album_artist: artist.into(),
            secs,
            ..Default::default()
        }
    }

    #[test]
    fn names_without_tags() {
        let is = |stem: &str, artist: &str, title: &str| assert_eq!(from_name(stem), (artist.to_string(), title.to_string()), "{stem}");
        is("Vela Moreau - Glasshouse", "Vela Moreau", "Glasshouse");
        is("03 - Vela Moreau - Glasshouse", "Vela Moreau", "Glasshouse");
        is("07. Low Tide", "", "Low Tide");
        is("low_tide", "", "low tide");
        is("1999", "", "1999");
        is("99 Luftballons", "", "99 Luftballons");
        is("02 Low Tide", "", "Low Tide");
        is("été", "", "été");
    }

    #[test]
    fn finds_the_servers_song() {
        let row = |id: &str, title: &str, artist: &str, secs: f64| (id.into(), title.into(), artist.into(), secs, format!("{artist}/{title}.mp3"));
        let server = ServerSongs::new(vec![row("a", "Low Tide", "Vela Moreau", 60.0), row("b", "Pardon Me", "Incubus", 200.0)]);
        // By its tags, whatever the file is called.
        assert_eq!(server.find(&song("/m/x.mp3", "Vela Moreau", "Low Tide", 61.0)), Some("a"));
        assert_eq!(server.find(&song("/m/x.mp3", "Vela Moreau, Other", "Low Tide (feat. Other)", 60.0)), Some("a"));
        // By its name, or its title in the artist's folder.
        assert_eq!(server.find(&song("/m/Vela Moreau - Low Tide.mp3", UNKNOWN_ARTIST, "x", 60.0)), Some("a"));
        assert_eq!(server.find(&song("/m/Vela Moreau/02 Low Tide.mp3", UNKNOWN_ARTIST, "Low Tide", 60.0)), Some("a"));
        // Another length, artist or version is another song.
        assert_eq!(server.find(&song("/m/x.mp3", "Vela Moreau", "Low Tide", 70.0)), None);
        assert_eq!(server.find(&song("/m/x.mp3", "Someone", "Low Tide", 60.0)), None);
        assert_eq!(server.find(&song("/m/x.mp3", "Incubus", "Pardon Me (Acoustic)", 200.0)), None);
    }

    #[test]
    fn imported_songs_and_the_server() {
        let file = std::env::temp_dir().join(format!("downtify-import-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut conn = db::open(&file).unwrap();
        let server = |id: &str, title: &str, artist: &str| json!({ "id": id, "title": title, "artist": artist, "album_artist": artist, "artist_id": "ar1", "album": "One", "album_id": "al1", "duration": 60.0, "file": format!("{artist}/{title}.mp3") });
        db::apply_library(&mut conn, true, &[server("s1", "First", "Vela"), server("s2", "Second", "Vela")], &[], 1).unwrap();
        db::set_local_file(&conn, "s2", "/music/second.mp3", 1).unwrap();
        let songs = || vec![song("/m/1.mp3", "Vela", "First", 60.0), song("/m/2.mp3", "Vela", "Second", 60.0), song("/m/3.mp3", "Vela", "Third", 60.0)];

        let mut r = ImportResult::default();
        let linked = store(&conn, songs(), 5, &mut r).unwrap();
        assert_eq!((r.added, r.linked, r.already), (1, 1, 1));
        assert_eq!(linked, [("s1".to_string(), "/m/1.mp3".to_string())]);
        let third = id_of("pc", "/m/3.mp3");
        let t = db::get_track(&conn, &third).unwrap().unwrap();
        assert!(t.imported && t.row["artist_id"] == "ar1");
        db::set_like(&conn, &third, true).unwrap();

        // Neither a full sync nor the server's likes touch it.
        db::apply_library(&mut conn, true, &[server("s1", "First", "Vela"), server("s2", "Second", "Vela")], &[], 2).unwrap();
        db::replace_likes(&mut conn, &["s1".to_string()]).unwrap();
        let t = db::get_track(&conn, &third).unwrap().unwrap();
        assert!(t.liked && !t.orphaned);
        assert!(give_way(&conn).unwrap().is_empty());

        // Once the server has the song, its own row takes over the file.
        db::apply_library(&mut conn, false, &[server("s3", "Third", "Vela")], &[], 3).unwrap();
        let replaced = give_way(&conn).unwrap();
        assert_eq!((replaced.len(), replaced[0].server.as_str(), replaced[0].liked), (1, "s3", true));
        assert!(db::get_track(&conn, &third).unwrap().is_none());
        assert_eq!(db::local_path(&conn, "s3").as_deref(), Some("/m/3.mp3"));
        drop(conn);
        let _ = std::fs::remove_file(&file);
    }
}
