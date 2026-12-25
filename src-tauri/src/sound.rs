//! WebKitGTK plays sound from ordinary web addresses only, not from the
//! `media` scheme. On Linux the songs are therefore served over HTTP, to this
//! computer only and under a secret address that changes at every start.

use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tauri::http::{header, Response, StatusCode};
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::media::{mime_for, parse_range, serve_imported_cover, serve_online};
use crate::{db, AppState};

const LONGEST_REQUEST: usize = 16 * 1024;

static ADDRESS: OnceLock<String> = OnceLock::new();

/// Where the player finds the songs, without the final slash.
#[tauri::command]
pub fn sound_address() -> Result<String, String> {
    ADDRESS.get().cloned().ok_or_else(|| "The songs can't be served to the player".into())
}

pub fn start(app: &AppHandle) -> std::io::Result<()> {
    let mut random = [0u8; 16];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut random)?;
    let secret: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let listener = tauri::async_runtime::block_on(TcpListener::bind("127.0.0.1:0"))?;
    let _ = ADDRESS.set(format!("http://{}/{secret}", listener.local_addr()?));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                // Out of file handles, for one: give it time to pass.
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                continue;
            };
            let (app, secret) = (app.clone(), secret.clone());
            // The player hangs up when it skips or seeks: not worth reporting.
            tauri::async_runtime::spawn(async move { answer(&app, stream, &secret).await.ok() });
        }
    });
    Ok(())
}

async fn answer(app: &AppHandle, mut stream: TcpStream, secret: &str) -> std::io::Result<()> {
    let Some((path, range)) = read_request(&mut stream).await? else {
        return refuse(&mut stream, StatusCode::BAD_REQUEST).await;
    };
    let route = path.strip_prefix('/').and_then(|p| p.strip_prefix(secret)).unwrap_or("");
    if let Some(id) = route.strip_prefix("/track/") {
        let state = app.state::<AppState>();
        let file = state.db.lock().ok().and_then(|conn| db::local_path(&conn, id)).map(PathBuf::from);
        match file {
            Some(file) => send_file(&mut stream, &file, range.as_deref()).await,
            None => refuse(&mut stream, StatusCode::NOT_FOUND).await,
        }
    } else if let Some(video_id) = route.strip_prefix("/online/") {
        send(&mut stream, serve_online(app, video_id, range.as_deref()).await).await
    } else if let Some(id) = route.strip_prefix("/cover/") {
        // For the desktop's media popup; the server's songs have a signed address.
        send(&mut stream, serve_imported_cover(app, id).await.unwrap_or(Err(StatusCode::NOT_FOUND))).await
    } else {
        refuse(&mut stream, StatusCode::NOT_FOUND).await
    }
}

/// The path and the `Range` header of a GET request.
async fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<(String, Option<String>)>> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() == LONGEST_REQUEST {
            return Ok(None);
        }
        head.push(stream.read_u8().await?);
    }
    let head = String::from_utf8_lossy(&head);
    let mut lines = head.lines();
    let mut request = lines.next().unwrap_or("").split(' ');
    let (Some("GET"), Some(path)) = (request.next(), request.next()) else { return Ok(None) };
    let range = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("range"))
        .map(|(_, value)| value.trim().to_string());
    Ok(Some((path.to_string(), range)))
}

async fn send_file(stream: &mut TcpStream, path: &Path, range: Option<&str>) -> std::io::Result<()> {
    let Ok(mut file) = tokio::fs::File::open(path).await else {
        return refuse(stream, StatusCode::NOT_FOUND).await;
    };
    let size = file.metadata().await?.len();
    let mut response = Response::builder()
        .header(header::CONTENT_TYPE, mime_for(path))
        .header(header::ACCEPT_RANGES, "bytes");
    let (start, length) = match range {
        None => (0, size),
        Some(range) => {
            let Some((start, end)) = parse_range(range, size) else {
                return refuse(stream, StatusCode::RANGE_NOT_SATISFIABLE).await;
            };
            response = response
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
            (start, end - start + 1)
        }
    };
    let response = response.header(header::CONTENT_LENGTH, length).body(()).map_err(std::io::Error::other)?;
    send_head(stream, &response).await?;
    file.seek(SeekFrom::Start(start)).await?;
    tokio::io::copy(&mut file.take(length), stream).await?;
    Ok(())
}

async fn send(stream: &mut TcpStream, answer: Result<Response<Vec<u8>>, StatusCode>) -> std::io::Result<()> {
    match answer {
        Ok(response) => {
            send_head(stream, &response).await?;
            stream.write_all(response.body()).await
        }
        Err(status) => refuse(stream, status).await,
    }
}

async fn refuse(stream: &mut TcpStream, status: StatusCode) -> std::io::Result<()> {
    let response = Response::builder().status(status).header(header::CONTENT_LENGTH, 0).body(());
    send_head(stream, &response.map_err(std::io::Error::other)?).await
}

async fn send_head<T>(stream: &mut TcpStream, response: &Response<T>) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {}\r\nConnection: close\r\n", response.status()).into_bytes();
    for (name, value) in response.headers() {
        head.extend_from_slice(format!("{name}: ").as_bytes());
        head.extend_from_slice(value.as_bytes());
        head.extend_from_slice(b"\r\n");
    }
    head.extend_from_slice(b"\r\n");
    stream.write_all(&head).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the player receives when it asks for `/song` with this header.
    async fn ask(file: &Path, header: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut player = TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
        player.write_all(format!("GET /song HTTP/1.1\r\n{header}\r\n").as_bytes()).await.unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        let (path, range) = read_request(&mut stream).await.unwrap().unwrap();
        assert_eq!(path, "/song");
        send_file(&mut stream, file, range.as_deref()).await.unwrap();
        drop(stream);
        let mut answer = String::new();
        player.read_to_string(&mut answer).await.unwrap();
        answer
    }

    #[tokio::test]
    async fn serves_a_song_whole_or_from_any_point() {
        let file = std::env::temp_dir().join(format!("downtify-sound-{}.flac", std::process::id()));
        std::fs::write(&file, "0123456789").unwrap();
        let whole = ask(&file, "").await;
        let end = ask(&file, "Range: bytes=7-\r\n").await;
        let beyond = ask(&file, "range: bytes=10-\r\n").await;
        std::fs::remove_file(&file).unwrap();
        assert!(whole.starts_with("HTTP/1.1 200 OK\r\n") && whole.contains("audio/flac"), "{whole}");
        assert!(whole.ends_with("\r\n\r\n0123456789"), "{whole}");
        assert!(end.starts_with("HTTP/1.1 206 ") && end.contains("content-range: bytes 7-9/10\r\n"), "{end}");
        assert!(end.ends_with("\r\n\r\n789"), "{end}");
        assert!(beyond.starts_with("HTTP/1.1 416 "), "{beyond}");
    }
}
