// The now-playing card at the top of the chat. It exists only while Windows reports a
// media session. The card is Kokonut UI's Now Playing, driven by real playback data.

import { mediaControl, type MediaInfo } from "./api";
import { NowPlaying } from "@/components/kokonutui/now-playing";

interface MediaCardProps {
  media: MediaInfo;
  /** Changes with every update from Windows, so the card knows when to resync. */
  stamp: number;
}

function send(action: Parameters<typeof mediaControl>[0], seconds?: number) {
  // Windows reports the new state back as an event, so a failure needs no message here.
  void mediaControl(action, seconds).catch(() => undefined);
}

export function MediaCard({ media, stamp }: MediaCardProps) {
  return (
    <NowPlaying
      className="orb-media-card orb-plain"
      accent="#f0b429"
      compact
      live={{
        title: media.title,
        artist: media.artist || media.source.replace(/\.exe$/i, ""),
        duration: media.duration,
        position: media.position,
        playing: media.status === "playing",
        canSeek: media.canSeek,
        thumbnail: media.thumbnail,
        stamp,
      }}
      onPlayPause={() => send("toggle")}
      onNext={() => send("next")}
      onPrevious={() => send("previous")}
      onSeek={(seconds) => send("seek", seconds)}
    />
  );
}
