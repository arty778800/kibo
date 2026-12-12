//! The Windows media session ("now playing") bridge.
//!
//! Windows keeps one list of everything that is playing audio or video: the
//! volume flyout and the lock screen read it. This file reads that same list
//! and tells the React side when the track, the play state or the position
//! jumps. Nothing here polls: Windows calls us back, we wait 100 ms for the
//! burst of callbacks to settle, read the session once, and emit a "media"
//! event only if something really changed.
//!
//! All Windows calls live on one background thread so they never block the
//! window. The commands below talk to that thread through a channel.

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use serde::Serialize;
use tauri::AppHandle;

/// What the card shows. Times are in seconds.
#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// "playing", "paused" or "stopped".
    pub status: String,
    pub position: f64,
    pub duration: f64,
    pub can_seek: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_play_pause: bool,
    /// Album art as a data URL, when the player gives one.
    pub thumbnail: Option<String>,
    /// Which app is playing, as Windows names it.
    pub source: String,
}

enum Msg {
    Refresh,
    Snapshot(Sender<Option<MediaInfo>>),
    Control(String, Option<f64>, Sender<Result<bool, String>>),
}

/// Handle kept in Tauri state. Cloning the sender is cheap.
pub struct MediaCtl {
    tx: Sender<Msg>,
}

impl MediaCtl {
    pub fn start(app: AppHandle) -> MediaCtl {
        let (tx, rx) = mpsc::channel();
        let tx_worker = tx.clone();
        std::thread::Builder::new()
            .name("orb-media".into())
            .spawn(move || worker(app, tx_worker, rx))
            .ok();
        MediaCtl { tx }
    }
}

fn snapshot(tx: Sender<Msg>) -> Option<MediaInfo> {
    let (reply, wait) = mpsc::channel();
    tx.send(Msg::Snapshot(reply)).ok()?;
    wait.recv_timeout(Duration::from_secs(4)).ok().flatten()
}

fn control(tx: Sender<Msg>, action: String, seconds: Option<f64>) -> Result<bool, String> {
    let (reply, wait) = mpsc::channel();
    tx.send(Msg::Control(action, seconds, reply))
        .map_err(|_| "Media control isn't running.".to_string())?;
    wait.recv_timeout(Duration::from_secs(4))
        .map_err(|_| "The media player didn't answer.".to_string())?
}

#[tauri::command]
pub async fn media_get(state: tauri::State<'_, MediaCtl>) -> Result<Option<MediaInfo>, String> {
    let tx = state.tx.clone();
    tauri::async_runtime::spawn_blocking(move || snapshot(tx))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn media_control(
    state: tauri::State<'_, MediaCtl>,
    action: String,
    seconds: Option<f64>,
) -> Result<bool, String> {
    let tx = state.tx.clone();
    tauri::async_runtime::spawn_blocking(move || control(tx, action, seconds))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(not(windows))]
fn worker(_app: AppHandle, _tx: Sender<Msg>, rx: Receiver<Msg>) {
    for msg in rx {
        match msg {
            Msg::Snapshot(reply) => {
                let _ = reply.send(None);
            }
            Msg::Control(_, _, reply) => {
                let _ = reply.send(Err("Media control needs Windows.".into()));
            }
            Msg::Refresh => {}
        }
    }
}

#[cfg(windows)]
use self::win::worker;

#[cfg(windows)]
mod win {
    use std::collections::HashMap;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use base64::Engine;
    use tauri::{AppHandle, Emitter};
    use windows::Foundation::TypedEventHandler;
    use windows::Media::Control::{
        CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionMediaProperties as Props,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
        MediaPropertiesChangedEventArgs, PlaybackInfoChangedEventArgs, SessionsChangedEventArgs,
        TimelinePropertiesChangedEventArgs,
    };
    use windows::Storage::Streams::DataReader;
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

    use super::{MediaInfo, Msg};

    /// The session we are listening to, and the tokens to stop listening.
    struct Hooked {
        session: Session,
        id: String,
        props: i64,
        playback: i64,
        timeline: i64,
    }

    impl Hooked {
        fn unhook(&self) {
            let _ = self.session.RemoveMediaPropertiesChanged(self.props);
            let _ = self.session.RemovePlaybackInfoChanged(self.playback);
            let _ = self.session.RemoveTimelinePropertiesChanged(self.timeline);
        }
    }

    fn hook(session: Session, tx: &Sender<Msg>) -> Option<Hooked> {
        let id = session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let t1 = tx.clone();
        let props = session
            .MediaPropertiesChanged(&TypedEventHandler::<Session, MediaPropertiesChangedEventArgs>::new(
                move |_, _| {
                    let _ = t1.send(Msg::Refresh);
                    Ok(())
                },
            ))
            .ok()?;
        let t2 = tx.clone();
        let playback = session
            .PlaybackInfoChanged(&TypedEventHandler::<Session, PlaybackInfoChangedEventArgs>::new(
                move |_, _| {
                    let _ = t2.send(Msg::Refresh);
                    Ok(())
                },
            ))
            .ok()?;
        let t3 = tx.clone();
        let timeline = session
            .TimelinePropertiesChanged(
                &TypedEventHandler::<Session, TimelinePropertiesChangedEventArgs>::new(move |_, _| {
                    let _ = t3.send(Msg::Refresh);
                    Ok(())
                }),
            )
            .ok()?;
        Some(Hooked { session, id, props, playback, timeline })
    }

    /// Windows FILETIME ticks (100 ns since 1601) for "now".
    fn now_filetime() -> i64 {
        let since_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() / 100)
            .unwrap_or(0) as i64;
        since_unix + 116_444_736_000_000_000
    }

    fn thumbnail(props: &Props) -> Option<String> {
        let reference = props.Thumbnail().ok()?;
        let stream = reference.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()? as u32;
        if size == 0 || size > 4_000_000 {
            return None;
        }
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        reader.LoadAsync(size).ok()?.get().ok()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        let mime = if bytes.starts_with(&[0x89, b'P']) { "image/png" } else { "image/jpeg" };
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        Some(format!("data:{mime};base64,{encoded}"))
    }

    /// Reads the session once. Thumbnails are cached by track.
    fn read(hooked: &Hooked, thumbs: &mut HashMap<String, Option<String>>) -> Option<MediaInfo> {
        let session = &hooked.session;
        let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
        let album = props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();
        if title.trim().is_empty() && artist.trim().is_empty() {
            return None;
        }
        let playback = session.GetPlaybackInfo().ok()?;
        let state = playback.PlaybackStatus().ok()?;
        let status = if state == Status::Playing {
            "playing"
        } else if state == Status::Paused {
            "paused"
        } else {
            "stopped"
        };
        let controls = playback.Controls().ok();
        let (can_seek, can_next, can_previous, can_play_pause) = match &controls {
            Some(c) => (
                c.IsPlaybackPositionEnabled().unwrap_or(false),
                c.IsNextEnabled().unwrap_or(false),
                c.IsPreviousEnabled().unwrap_or(false),
                c.IsPlayPauseToggleEnabled().unwrap_or(false)
                    || c.IsPlayEnabled().unwrap_or(false)
                    || c.IsPauseEnabled().unwrap_or(false),
            ),
            None => (false, false, false, false),
        };

        let (mut position, mut duration) = (0.0_f64, 0.0_f64);
        if let Ok(tl) = session.GetTimelineProperties() {
            let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
            let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
            duration = ((end - start).max(0) as f64) / 1e7;
            position = ((pos - start).max(0) as f64) / 1e7;
            if status == "playing" {
                if let Ok(updated) = tl.LastUpdatedTime() {
                    let elapsed = ((now_filetime() - updated.UniversalTime).max(0) as f64) / 1e7;
                    // A stale stamp (hours old) means the player never updates it.
                    if elapsed < 6.0 * 3600.0 {
                        position += elapsed;
                    }
                }
            }
            if duration > 0.0 {
                position = position.min(duration);
            }
        }

        let key = format!("{title}\u{1f}{artist}\u{1f}{album}\u{1f}{}", hooked.id);
        if thumbs.len() > 12 {
            thumbs.clear();
        }
        let thumb = thumbs.entry(key).or_insert_with(|| thumbnail(&props)).clone();

        Some(MediaInfo {
            title,
            artist,
            album,
            status: status.to_string(),
            position,
            duration,
            can_seek: can_seek && duration > 0.0,
            can_next,
            can_previous,
            can_play_pause,
            thumbnail: thumb,
            source: hooked.id.clone(),
        })
    }

    fn run_control(session: &Session, action: &str, seconds: Option<f64>) -> Result<bool, String> {
        let op = match action {
            "toggle" => session.TryTogglePlayPauseAsync(),
            "play" => session.TryPlayAsync(),
            "pause" => session.TryPauseAsync(),
            "next" => session.TrySkipNextAsync(),
            "previous" => session.TrySkipPreviousAsync(),
            "seek" => {
                let ticks = (seconds.unwrap_or(0.0).max(0.0) * 1e7) as i64;
                session.TryChangePlaybackPositionAsync(ticks)
            }
            _ => return Err("Unknown media action.".into()),
        };
        op.and_then(|o| o.get()).map_err(|e| e.message())
    }

    /// True when the card would look different from what we sent last.
    fn changed(last: &Option<(MediaInfo, Instant)>, now: &Option<MediaInfo>) -> bool {
        match (last, now) {
            (None, None) => false,
            (Some((a, at)), Some(b)) => {
                let expected = if a.status == "playing" { a.position + at.elapsed().as_secs_f64() } else { a.position };
                a.title != b.title
                    || a.artist != b.artist
                    || a.album != b.album
                    || a.status != b.status
                    || a.can_seek != b.can_seek
                    || a.can_next != b.can_next
                    || a.can_previous != b.can_previous
                    || a.can_play_pause != b.can_play_pause
                    || a.thumbnail.is_some() != b.thumbnail.is_some()
                    || (a.duration - b.duration).abs() > 0.5
                    || (b.position - expected).abs() > 1.5
            }
            _ => true,
        }
    }

    pub fn worker(app: AppHandle, tx: Sender<Msg>, rx: Receiver<Msg>) {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let manager = match Manager::RequestAsync().and_then(|op| op.get()) {
            Ok(m) => m,
            Err(_) => {
                // No media session service (rare). Answer "nothing playing" forever.
                for msg in rx {
                    match msg {
                        Msg::Snapshot(reply) => {
                            let _ = reply.send(None);
                        }
                        Msg::Control(_, _, reply) => {
                            let _ = reply.send(Err("Windows media control isn't available.".into()));
                        }
                        Msg::Refresh => {}
                    }
                }
                return;
            }
        };

        let t1 = tx.clone();
        let _ = manager.CurrentSessionChanged(
            &TypedEventHandler::<Manager, CurrentSessionChangedEventArgs>::new(move |_, _| {
                let _ = t1.send(Msg::Refresh);
                Ok(())
            }),
        );
        let t2 = tx.clone();
        let _ = manager.SessionsChanged(&TypedEventHandler::<Manager, SessionsChangedEventArgs>::new(
            move |_, _| {
                let _ = t2.send(Msg::Refresh);
                Ok(())
            },
        ));

        let mut hooked: Option<Hooked> = None;
        let mut thumbs: HashMap<String, Option<String>> = HashMap::new();
        let mut last: Option<(MediaInfo, Instant)> = None;
        let mut dirty = true;

        // Keep `hooked` pointing at Windows' current session.
        let sync = |hooked: &mut Option<Hooked>| {
            let current = manager.GetCurrentSession().ok();
            let current_id = current
                .as_ref()
                .and_then(|s| s.SourceAppUserModelId().ok())
                .map(|s| s.to_string());
            let same = match (&*hooked, &current_id) {
                (Some(h), Some(id)) => &h.id == id,
                (None, None) => true,
                _ => false,
            };
            if same {
                return;
            }
            if let Some(old) = hooked.take() {
                old.unhook();
            }
            if let Some(session) = current {
                *hooked = hook(session, &tx);
            }
        };

        loop {
            let wait = if dirty { Duration::from_millis(100) } else { Duration::from_secs(3600) };
            match rx.recv_timeout(wait) {
                Ok(Msg::Refresh) => dirty = true,
                Ok(Msg::Snapshot(reply)) => {
                    sync(&mut hooked);
                    let info = hooked.as_ref().and_then(|h| read(h, &mut thumbs));
                    let _ = reply.send(info);
                }
                Ok(Msg::Control(action, seconds, reply)) => {
                    sync(&mut hooked);
                    let result = match &hooked {
                        Some(h) => run_control(&h.session, &action, seconds),
                        None => Err("Nothing is playing.".to_string()),
                    };
                    let _ = reply.send(result);
                    dirty = true;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if !dirty {
                        continue;
                    }
                    dirty = false;
                    sync(&mut hooked);
                    let info = hooked.as_ref().and_then(|h| read(h, &mut thumbs));
                    if changed(&last, &info) {
                        let _ = app.emit("media", &info);
                        last = info.map(|i| (i, Instant::now()));
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
