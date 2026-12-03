# Architecture
## Components and status
- `src/lib.rs`: native-testable path resolution, bounded plain-text and LRC decoding, fallback messages, playback state and debug-history limits.
- `src/wasm.rs`: Extism exports and minimal host-call adapter.
- `plugin.toml`, `panel/panel.toml`: API 1.3 panel manifest, file-read permission, boolean debug setting, resizable skin-framed layout and Reload command.
- `tools/build.sh`, `tools/link.sh`: locked build/staging and non-overwriting installation symlink.
- `tools/host-check.rs`, `tools/test-host.py`: actual-host WASM integration checks against a supplied source tree; generated Cargo artifacts stay under `target/`.
- `tests/lyrics.rs`: native behavior tests. `dist/lyrics/` contains generated runtime artifacts; `backup/` holds dated rollback/source snapshots.
Complete and installed on 2026-12-03: 15 native tests, native and WASM Clippy with warnings denied, and actual-host WASM integration checks pass. The desktop checks verified the exact `02 Loser.txt` example (57 lines), missing-sidecar instructions, Reload, pause/stop, mouse-wheel scrolling, corner resizing, magnetic edge snapping, docked-group movement and automatic panel reopening after restart. The host integration check verifies LRC-first sidecar discovery, timed TXT fallback, timestamp publication and stanza preservation; the final player has Lyrics visible, and debug is off.
The host executable was rebuilt from upstream `main` and installed as `popamp-plus 1.4.0`, preserving the existing playlist and configuration. Pacman's database still records the replaced `popamp-plus-bin 1.4.0dev.g94b208e-1` package, so a package upgrade can replace the executable. The original executable and source snapshot are backed up outside this repository; no host patches or commits were made.
## Interfaces
No database, schema, HTTP endpoints, online APIs or companion service exist.
The API dependency is pinned to `popamp-plugin-api` commit `d09c22db1d58d82cfb39768f2bc2c309fe9e1656`. Compatible host under test: upstream `94b208eb3af2040420e68e3f4b08ad87ff2ca217`, player 1.4.0 built with `plus`.
Exports: `api_version`, `on_load`, `on_track`, `on_state`, `on_command`. Host imports: `popamp_read`, `popamp_publish`, `popamp_state_get`, `popamp_state_set`, `popamp_now`. No WASI, network or process execution is requested.
Publications bind `title`, `status` and `lyrics` lines, with LRC timestamps in milliseconds when supplied. The native host validates publications, drops late results after track changes, draws the skin frame, highlights and automatically advances to the current timed line, and manages docking/window persistence. `reload` reruns the last track read while active. Paused lyrics stay visible; stopped playback publishes an idle view while retaining an in-memory cache for resume.
## Business rules and safety bounds
The final audio extension becomes `.lrc` first and then `.txt`, with the same directory and exact base name; TXT is read only if LRC is absent. Both formats use the same parser and accept line timestamps. Only `file://` URLs are percent-decoded; bare `%` in a path is literal. Nonlocal URLs never trigger reads. All reads go through the host's user-approved, canonicalized folder sandbox. Leading LRC timestamps are `[mm:ss]` with optional one-to-three digit fractions separated by `.` or `:`; each creates a line timestamp in milliseconds and automatically advances the panel. A following section label stays literal and timed, so `[01:30:31][Verse 1]` publishes **[Verse 1]** at 90.310 seconds; malformed bracket text remains literal and untimed.
One read requests 256 KiB + 1 byte to detect oversized files without silently truncating. UTF-8/BOM and LF/CRLF/CR are accepted, tabs expand to four spaces, stanza breaks remain. Binary/control characters, oversized input, over 5,000 lines and lines over 1,000 Unicode characters produce explanatory messages. Fallback paths are split for readability. Metadata is sanitized within host text bounds.
The debug boolean defaults off. If enabled, timestamped diagnostic metadata is kept via the host's atomic JSON state API, at most 80 entries and 64 KiB. Logging failures do not break rendering; lyric contents are never logged. The host's independent file-access audit journal remains outside that boolean.
## Persistence
`~/.config/popamp/plugin-settings/lyrics/settings.ini`: host-managed settings and window placement.
`~/.config/popamp/plugin-settings/lyrics/access.ini`: host-managed folder permission/grant.
`~/.config/popamp/plugin-settings/lyrics/state.json`: optional bounded debug history, written only when debug is enabled.
Paths follow the host's XDG/portable configuration. No plugin-owned arbitrary filesystem writes occur.
## Known constraints
The reviewed host does not expose single-click playlist-selection events or text wrapping. Untimed text scrolls manually; LRC timing is line-level only, with no word-by-word karaoke. The supported local path convention is POSIX. Missing files and some inaccessible/missing parent paths share the host's generic “no such file or folder here” response and cannot always be distinguished more precisely. No host patches are needed.
