# CONCEPT — upstream issue obs-rust/obs-studio (NIET gepubliceerd)

Status: **concept**. Niet gepost. Publicatie alleen na expliciet "go" van
Patrick (openbaar issue onder account `amsterdamboomer`).

Duplicaatcheck uitgevoerd (2026-11-04): geen bestaand issue over zwarte frames
op een AirPlay-display. Wel relevant: **#1266 (closed)** — "obs-websocket:
GetInputPropertiesListPropertyItems aborts OBS on a list item with no name or
value" — dat beschrijft dezelfde lege-lijst-item-conditie die wij hieronder
tegenkomen.

---

**Title:** mac-capture: `screen_capture` delivers black frames on an AirPlay
display while `display_capture` works

**Labels:** bug, macos

## Environment

| | |
|---|---|
| OBS | OBS-Studio-Rust 1.0.0 (based on OBS 33.0.0-beta6-2803-g7dcabc390), official notarized arm64 build |
| macOS | 27.2 (Apple Silicon, arm64) |
| Display | "Apple TV 4K (AirPlay): 1920x1080 @ 0,0" — the Mac is screen-mirroring to an Apple TV |
| Permissions | Screen capture, microphone, camera and input monitoring all reported `granted` in the OBS log |

## Steps to reproduce

1. Add a **Screen Capture** source (`screen_capture`), type = Display.
2. Leave `capture_audio` at its default or set it to `true`.
3. Preview or record for a few seconds.

## Expected behaviour

The AirPlay display's content is captured, as it is by the legacy
`display_capture` source added to the same scene.

## Actual behaviour

Video is entirely black; audio is absent.

Measured with ffmpeg `signalstats` on the recorded file:

| Source kind | YAVG | video bitrate | audio |
|---|---|---|---|
| `screen_capture` | **16** (limited-range black) | 33 kb/s | silent (`0.0000`, `-inf dBFS`) |
| `display_capture` (same display, same scene) | **68.8** | 714 kb/s | n/a |

Both captures are 1920x1080, and the two recordings differ only in the source
kind, so the encoder path is not the variable.

## Additional observation: the display list contains an empty first entry

`GetInputPropertiesListPropertyItems` on `display_uuid` returns two items:

```
item 0: itemName = ' '                                itemValue = ''
item 1: itemName = 'Apple TV 4K (AirPlay): 1920x1080 @ 0,0'
        itemValue = 'F51053A3-1E06-4055-94DF-A2146E78E9E8'
```

Item 0 is empty and is the one a default-constructed source ends up using, so
the source silently records black instead of failing. Selecting the valid
AirPlay UUID explicitly does **not** fix it — the captured stream is still
black (YAVG 16), which points at the ScreenCaptureKit stream itself rather than
at display selection.

This empty-list-item condition is the same shape as the already-closed
#1266 (which was about that empty item aborting OBS); here it silently
degrades a source instead of crashing.

## Notes

- The dedicated system-audio source from the same plugin works fine on this
  machine: `sck_audio_capture` with `{"type": 0}` (Desktop) captured a 440 Hz
  test tone at -21.1 dBFS. So ScreenCaptureKit audio capture is functional; it
  is specifically the video stream on the AirPlay display that is black.
- No loopback device is involved; BlackHole 2ch/16ch are installed but unused
  for this test.
- If AirPlay displays are simply unsupported by ScreenCaptureKit, a warning in
  the source properties (like the existing `SCK.AudioUnavailable` warning) plus
  hiding/flagging the empty `display_uuid` entry would turn a silent
  black-frame recording into an actionable message.

## Workaround

Use `display_capture`, which captures the AirPlay display correctly.
