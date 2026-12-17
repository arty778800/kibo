//! Microphone in, voice out, both through xAI with the same API key.
//!
//! Speech to text: `POST https://api.x.ai/v1/stt` (multipart, model
//! `grok-voice-transcribe-2.0`). Text to speech: `POST https://api.x.ai/v1/tts`
//! (JSON in, MP3 bytes out, default voice `eve`). Checked against xAI's
//! voice docs on 2026-12-05.

use base64::Engine;
use std::time::Duration;

use crate::settings::{self, Settings, STT_MODEL, STT_URL, TTS_URL};

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|err| format!("Could not start the network client: {err}"))
}

fn require_key(settings: &Settings) -> Result<(), String> {
    if settings.api_key.is_empty() {
        Err("Add your xAI API key in Settings before using voice.".into())
    } else {
        Ok(())
    }
}

/// The upload's file name for a recording type: WebM/Opus from WebView2 and WebKitGTK, MP4/AAC from
/// macOS WKWebView, and WAV/MP3/Ogg for anything else that shows up.
fn stt_filename(mime: &str) -> &'static str {
    let mime = mime.to_ascii_lowercase();
    if mime.contains("wav") {
        "speech.wav"
    } else if mime.contains("mpeg") || mime.contains("mp3") {
        "speech.mp3"
    } else if mime.contains("mp4") || mime.contains("m4a") || mime.contains("aac") {
        "speech.m4a"
    } else if mime.contains("ogg") {
        "speech.ogg"
    } else {
        "speech.webm"
    }
}

#[tauri::command]
pub async fn transcribe(app: tauri::AppHandle, audio_base64: String, mime: String) -> Result<String, String> {
    let settings = settings::load(&app)?.normalized();
    require_key(&settings)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(audio_base64.trim())
        .map_err(|_| "The recording could not be read.".to_string())?;
    if bytes.is_empty() {
        return Err("The recording was empty. Hold the talk key a little longer.".into());
    }
    if bytes.len() > 12_000_000 {
        return Err("That recording is too long.".into());
    }
    let mime = if mime.starts_with("audio/") {
        mime
    } else {
        "audio/webm".into()
    };
    let filename = stt_filename(&mime);
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name(filename)
        .mime_str(&mime.split(';').next().unwrap_or("audio/webm"))
        .map_err(|err| format!("Could not pack the recording: {err}"))?;
    let form = reqwest::multipart::Form::new()
        .text("model", STT_MODEL)
        .part("file", part);

    let response = client()?
        .post(STT_URL)
        .bearer_auth(&settings.api_key)
        .header("user-agent", "Sidekix/0.9.5")
        .multipart(form)
        .send()
        .await
        .map_err(|err| {
            eprintln!("Sidekix: speech-to-text failed: {err}");
            "Couldn't reach xAI speech-to-text. Check your connection.".to_string()
        })?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(crate::chat::friendly_http_error(status.as_u16(), &body));
    }
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| "xAI sent a transcript Sidekix could not read.".to_string())?;
    let text = value
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if text.is_empty() {
        Err("No words were picked up. Try again a bit closer to the mic.".into())
    } else {
        Ok(text)
    }
}

#[tauri::command]
pub async fn speak(app: tauri::AppHandle, text: String) -> Result<String, String> {
    let settings = settings::load(&app)?.normalized();
    if settings.muted {
        return Ok(String::new());
    }
    require_key(&settings)?;
    let text = text.trim();
    if text.is_empty() {
        return Ok(String::new());
    }
    // A long answer is still in the chat. Speaking all of it would take a while.
    let spoken: String = text.chars().take(1500).collect();
    let response = client()?
        .post(TTS_URL)
        .bearer_auth(&settings.api_key)
        .header("user-agent", "Sidekix/0.9.5")
        .json(&serde_json::json!({
            "text": spoken,
            "voice_id": settings.voice_id,
            "language": "en",
        }))
        .send()
        .await
        .map_err(|err| {
            eprintln!("Sidekix: text-to-speech failed: {err}");
            "Couldn't reach xAI text-to-speech.".to_string()
        })?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(crate::chat::friendly_http_error(status.as_u16(), &body));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "xAI's voice reply was cut off.".to_string())?;
    if bytes.is_empty() {
        return Err("xAI returned silent audio.".into());
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::stt_filename;

    #[test]
    fn recordings_keep_their_file_type() {
        assert_eq!(stt_filename("audio/webm;codecs=opus"), "speech.webm");
        assert_eq!(stt_filename("audio/webm"), "speech.webm");
        assert_eq!(stt_filename("audio/mp4"), "speech.m4a");
        assert_eq!(stt_filename("audio/mp4;codecs=mp4a.40.2"), "speech.m4a");
        assert_eq!(stt_filename("audio/x-m4a"), "speech.m4a");
        assert_eq!(stt_filename("audio/ogg;codecs=opus"), "speech.ogg");
        assert_eq!(stt_filename("audio/wav"), "speech.wav");
        assert_eq!(stt_filename("audio/mpeg"), "speech.mp3");
    }
}
