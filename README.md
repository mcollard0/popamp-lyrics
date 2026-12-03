# Lyrics for Popamp Plus
A local-only lyrics panel using Popamp's native skin frame, snapping and docking. **Requires the [Popamp](https://github.com/popamp/popamp) (Winamp clone) music player to function** — specifically a host with panel/event API 1.3, such as the reviewed **Popamp Plus 1.4.0 development snapshot `94b208e`** (Player 1.3.0 cannot load it).
## Sidecar convention
The plug-in tries a same-base `.lrc` sidecar first, then falls back to `.txt` only when no LRC file exists:
- `Mysong.mp3` → `Mysong.lrc` → `Mysong.txt`
- `01. Song.live.flac` → `01. Song.live.lrc` → `01. Song.live.txt`
Save UTF-8 plain text. BOM, LF, CRLF and CR line endings are accepted; blank stanzas are preserved. Standard leading LRC timestamps (`[mm:ss]`, `[mm:ss.d]`, `[mm:ss.dd]`, `[mm:ss.ddd]` or colon-centisecond `[mm:ss:cc]`) highlight and automatically advance the panel to the current lyric; multiple timestamps on one line repeat that lyric at each time. A following natural label remains visible and timed, so `[01:30:31][Verse 1]` displays and advances to **[Verse 1]** at 90.310 seconds. Untimestamped lines remain static. Nothing is downloaded and music files are never modified. Missing or empty files show **No Lyrics Found**, the expected path and instructions. Denied access and invalid files have distinct messages.
Lyrics follow actual playback, including automatic track changes, not single-click playlist selection. Pause retains lyrics; stop shows an idle prompt. Use **Reload** after editing a sidecar.
## Build and install
Run `bash tools/build.sh` from this project. It tests the native logic, builds `wasm32-unknown-unknown`, and stages `dist/lyrics/`. Rust 1.96+ and the WASM target libraries are required. Dependencies and the API revision are locked.
Run `bash tools/link.sh` only after a successful build. It creates `~/.local/share/popamp/plugins/lyrics` pointing to `dist/lyrics`, refusing to overwrite another installation.
Restart Popamp, then use **Preferences → Plug-ins → Lyrics** to enable it and allow the music folder. Open **Lyrics** from the main menu. Popamp draws its frame and owns its placement, resizing and docking. Use the mouse wheel to scroll.
## Debugging
The **Debug log** boolean in the plug-in settings defaults to **false**. When true, the host writes a bounded JSON event history to:
`~/.config/popamp/plugin-settings/lyrics/state.json`
The last 80 entries are retained, additionally capped at 64 KiB of serialized JSON. Entries contain timestamps, event/result metadata and sidecar paths, not lyric contents. Turning debugging off stops further writes; it does not delete an existing history. XDG/portable installations use their own Popamp configuration directory.
The host also independently records permitted/refused file requests in `~/.local/share/popamp/plugins/.journal/lyrics.log`; that audit journal is not controlled by the debug setting.
## Tests and constraints
- `cargo test --locked`
- `cargo clippy --locked --all-targets -- -D warnings`
- `cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings`
- `python tools/test-host.py /path/to/pinned/popamp/source --target-dir /path/to/host/target`
The final command runs the actual WASM with the host's manifest, panel, event and read-permission implementation. It uses temporary fixtures and reads the supplied Loser sidecar if available, never changing music.
Sidecars are limited to 256 KiB, 5,000 published lines and 1,000 Unicode characters per lyric line. This host clips long lines rather than wrapping them; enlarge the panel or add line breaks. LRC line timing is supported, but per-word karaoke timing, online lookup and a single-selection hook are not. Local POSIX paths and local `file://` URLs are supported.
## Removal and host rollback
Remove only the `lyrics` symlink to uninstall the plug-in; source and settings can remain. The original 1.3.0 pacman package and pre-upgrade settings are preserved under `backup/pre-upgrade-*`. The separately built host is an unreleased upstream development snapshot, not an official 1.4.0 release.
