// Push-to-talk recording. The bytes go to Rust, which sends them to xAI.
// An AnalyserNode on the same stream lets the orb swell with the voice.

let recorder: MediaRecorder | null = null;
let chunks: Blob[] = [];
let audioCtx: AudioContext | null = null;
let micAnalyser: AnalyserNode | null = null;
let speechAnalyser: AnalyserNode | null = null;
let speechSource: AudioBufferSourceNode | null = null;
const levelSamples = new Uint8Array(128);

function context(): AudioContext {
  if (!audioCtx) audioCtx = new AudioContext();
  return audioCtx;
}

/** 0..1 loudness of the mic while held, or of the spoken reply. */
export function liveLevel(): number {
  const analyser = speechAnalyser ?? micAnalyser;
  if (!analyser) return 0;
  analyser.getByteTimeDomainData(levelSamples);
  let sum = 0;
  for (let i = 0; i < levelSamples.length; i++) {
    const v = (levelSamples[i] - 128) / 128;
    sum += v * v;
  }
  return Math.min(1, Math.sqrt(sum / levelSamples.length) * 3.4);
}

/**
 * The first recording format this webview supports. WebView2 (Windows) and WebKitGTK record WebM/Opus;
 * WKWebView (macOS) records MP4/AAC. "" means the browser default. The format actually used is
 * read back from the recorder and sent to Rust with the bytes, so xAI gets the right file type.
 */
const RECORDER_MIMES = ["audio/webm;codecs=opus", "audio/webm", "audio/mp4;codecs=mp4a.40.2", "audio/mp4", "audio/ogg;codecs=opus"];
function recorderMime(): string {
  if (typeof MediaRecorder.isTypeSupported !== "function") return "";
  return RECORDER_MIMES.find((type) => MediaRecorder.isTypeSupported(type)) ?? "";
}

export async function startMic(): Promise<void> {
  if (recorder && recorder.state === "recording") return;
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  const ctx = context();
  if (ctx.state === "suspended") await ctx.resume();
  const node = ctx.createMediaStreamSource(stream);
  const analyser = ctx.createAnalyser();
  analyser.fftSize = 256;
  node.connect(analyser);
  micAnalyser = analyser;
  const mime = recorderMime();
  const rec = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
  chunks = [];
  rec.ondataavailable = (event) => {
    if (event.data.size > 0) chunks.push(event.data);
  };
  rec.start();
  recorder = rec;
}

export function stopMic(): Promise<{ base64: string; mime: string }> {
  const rec = recorder;
  if (!rec) return Promise.reject(new Error("The microphone is not recording."));
  return new Promise((resolve, reject) => {
    rec.onstop = () => {
      rec.stream.getTracks().forEach((track) => track.stop());
      recorder = null;
      micAnalyser = null;
      const blob = new Blob(chunks, { type: rec.mimeType || "audio/webm" });
      chunks = [];
      const reader = new FileReader();
      reader.onerror = () => reject(new Error("Could not read the recording."));
      reader.onload = () => {
        const result = String(reader.result ?? "");
        const base64 = result.split(",")[1] ?? "";
        resolve({ base64, mime: blob.type || "audio/webm" });
      };
      reader.readAsDataURL(blob);
    };
    rec.stop();
  });
}

let current: HTMLAudioElement | null = null;

/** Play MP3 from xAI through an analyser so the orb can pulse with it. */
export async function playMp3(base64: string): Promise<void> {
  current?.pause();
  try {
    speechSource?.stop();
  } catch {
    // The buffer may already have finished.
  }
  speechAnalyser = null;
  try {
    const ctx = context();
    if (ctx.state === "suspended") await ctx.resume();
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    const decoded = await ctx.decodeAudioData(bytes.buffer.slice(0));
    const source = ctx.createBufferSource();
    const analyser = ctx.createAnalyser();
    analyser.fftSize = 256;
    source.buffer = decoded;
    source.connect(analyser);
    analyser.connect(ctx.destination);
    speechSource = source;
    speechAnalyser = analyser;
    return await new Promise((resolve) => {
      source.onended = () => {
        if (speechSource === source) {
          speechSource = null;
          speechAnalyser = null;
        }
        resolve();
      };
      source.start();
    });
  } catch {
    speechAnalyser = null;
    const audio = new Audio(`data:audio/mpeg;base64,${base64}`);
    current = audio;
    return await new Promise((resolve) => {
      audio.onended = () => resolve();
      audio.onerror = () => resolve();
      void audio.play().catch(() => resolve());
    });
  }
}
