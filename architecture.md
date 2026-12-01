# Architecture
## Components and status
- `src/lib.rs`: native-testable path resolution, bounded text decoding, fallback messages, playback state and debug-history limits.
- `src/wasm.rs`: Extism exports and minimal host-call adapter.
- `plugin.toml`, `panel/panel.toml`: API 1.3 panel manifest, file-read permission, boolean debug setting, resizable skin-framed layout and Reload command.
- `tools/build.sh`, `tools/link.sh`: locked build/staging and non-overwriting installation symlink.
- `tools/host-check.rs`, `tools/test-host.py`: actual-host WASM integration checks against a supplied source tree; generated Cargo artifacts stay under `target/`.
- `tests/lyrics.rs`: native behavior tests. `dist/lyrics/` contains generated runtime artifacts; `backup/` holds dated rollback/source snapshots.
Complete and installed on 2026-12-01: 10 native tests, native and WASM Clippy with warnings denied, and actual-host WASM integration checks pass. The desktop checks verified the exact `02 Loser.txt` example (57 lines), missing-sidecar instructions, Reload, pause/stop, mouse-wheel scrolling, corner resizing, magnetic edge snapping, docked-group movement and automatic panel reopening after restart. The final player has Loser paused with Lyrics visible, and debug is off.
The host was upgraded through pacman as `popamp-plus-bin 1.4.0dev.g94b208e-1`, preserving all 42,745 playlist entries and their order. The package and build recipe live in `../popamp-build/package/`; the original package/configuration are backed up under `backup/`. No host patches or commits were made.
## Interfaces
No database, schema, HTTP endpoints, online APIs or companion service exist.
The API dependency is pinned to `popamp-plugin-api` commit `d09c22db1d58d82cfb39768f2bc2c309fe9e1656`. Compatible host under test: upstream `94b208eb3af2040420e68e3f4b08ad87ff2ca217`, player 1.4.0 built with `plus`.
Exports: `api_version`, `on_load`, `on_track`, `on_state`, `on_command`. Host imports: `popamp_read`, `popamp_publish`, `popamp_state_get`, `popamp_state_set`, `popamp_now`. No WASI, network or process execution is requested.
Publications bind `title`, `status` and untimed `lyrics` lines. The native host validates publications, drops late results after track changes, draws the skin frame and manages docking/window persistence. `reload` reruns the last track read while active. Paused lyrics stay visible; stopped playback publishes an idle view while retaining an in-memory cache for resume.
## Business rules and safety bounds
The final audio extension becomes `.txt`, with the same directory and exact base name. Only `file://` URLs are percent-decoded; bare `%` in a path is literal. Nonlocal URLs never trigger reads. All reads go through the host's user-approved, canonicalized folder sandbox.
One read requests 256 KiB + 1 byte to detect oversized files without silently truncating. UTF-8/BOM and LF/CRLF/CR are accepted, tabs expand to four spaces, stanza breaks remain. Binary/control characters, oversized input, over 5,000 lines and lines over 1,000 Unicode characters produce explanatory messages. Fallback paths are split for readability. Metadata is sanitized within host text bounds.
The debug boolean defaults off. If enabled, timestamped diagnostic metadata is kept via the host's atomic JSON state API, at most 80 entries and 64 KiB. Logging failures do not break rendering; lyric contents are never logged. The host's independent file-access audit journal remains outside that boolean.
## Persistence
`~/.config/popamp/plugin-settings/lyrics/settings.ini`: host-managed settings and window placement.
`~/.config/popamp/plugin-settings/lyrics/access.ini`: host-managed folder permission/grant.
`~/.config/popamp/plugin-settings/lyrics/state.json`: optional bounded debug history, written only when debug is enabled.
Paths follow the host's XDG/portable configuration. No plugin-owned arbitrary filesystem writes occur.
## Known constraints
The reviewed host does not expose single-click playlist-selection events or text wrapping. Plain text scrolls manually; there are no timings. The supported local path convention is POSIX. Missing files and some inaccessible/missing parent paths share the host's generic “no such file or folder here” response and cannot always be distinguished more precisely. No host patches are needed.
