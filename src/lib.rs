//! Local-only lyrics logic, independent of Extism so native tests exercise it.

use percent_encoding::percent_decode_str;
use popamp_plugin_api::{ FileData, Line, NowPlaying, PlayState, Publish, ReadRequest, LINES_MAX, TEXT_MAX };
use serde::{ Deserialize, Serialize };
use std::path::Path;

#[cfg( target_arch = "wasm32" )]
mod wasm;

pub const MAX_BYTES: usize = 256 * 1024;
pub const DEBUG_ENTRIES: usize = 80;
const HELP_WIDTH: usize = 55;

/// Finds same-base LRC and TXT sidecars, without using metadata or decoding a bare path.
pub fn sidecar_paths( location: &str ) -> Result<(String, String), String> {
    let decoded;
    let path = if let Some( uri ) = location.strip_prefix( "file://" ) {
        let local = if uri.starts_with( '/' ) { uri } else if let Some( path ) = uri.strip_prefix( "localhost/" ) {
            decoded = format!( "/{path}" );
            &decoded
        } else { return Err( "Only local file URLs have sidecars.".into() ); };
        percent_decode_str( local.split( [ '?', '#' ] ).next().unwrap_or_default() ).decode_utf8().map_err( |_| "The file URL is not valid UTF-8." )?.into_owned()
    } else {
        if !location.starts_with( '/' ) { return Err( "Play a local audio file to load a sidecar.".into() ); }
        location.to_string()
    };
    if path.ends_with( '/' ) || path.contains( '\0' ) || Path::new( &path ).file_name().is_none() {
        return Err( "The track does not name a local audio file.".into() );
    }
    let path = Path::new( &path );
    Ok( ( path.with_extension( "lrc" ).to_string_lossy().into_owned(), path.with_extension( "txt" ).to_string_lossy().into_owned() ) )
}

/// The preferred LRC path, for callers that need one sidecar path.
pub fn sidecar_path( location: &str ) -> Result<String, String> {
    sidecar_paths( location ).map( |( lrc, _ )| lrc )
}

fn is_missing( error: &str ) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains( "no such file" ) || lower.contains( "not found" )
}

/// Keep every publication within the host's single-line text bound.
pub fn label( text: &str ) -> String {
    text.chars().map( |c| if c.is_control() { ' ' } else { c } ).take( TEXT_MAX ).collect()
}

fn line( text: impl Into<String> ) -> Line {
    Line { text: text.into(), ..Line::default() }
}

/// Turns one LRC timestamp, without its square brackets, into milliseconds.
fn lrc_timestamp( timestamp: &str ) -> Option<u64> {
    let ( minutes, rest ) = timestamp.split_once( ':' )?;
    let minutes = minutes.parse::<u64>().ok()?;
    let ( seconds, fraction ) = match rest.split_once( '.' ).or_else( || rest.split_once( ':' ) ) {
        Some( ( seconds, fraction ) ) => ( seconds, Some( fraction ) ),
        None => ( rest, None ),
    };
    let seconds = seconds.parse::<u64>().ok()?;
    if seconds >= 60 { return None; }
    let millis = match fraction {
        None => 0,
        Some( fraction ) if ( 1..=3 ).contains( &fraction.len() ) && fraction.bytes().all( |byte| byte.is_ascii_digit() ) => {
            let value = fraction.parse::<u64>().ok()?;
            match fraction.len() {
                1 => value * 100,
                2 => value * 10,
                _ => value,
            }
        }
        _ => return None,
    };
    minutes.checked_mul( 60 )?.checked_add( seconds )?.checked_mul( 1000 )?.checked_add( millis )
}

/// Parses leading LRC timestamps. Multiple timestamps publish the same lyric
/// at every time; a following section label or other bracket text stays literal.
fn lrc_lines( text: &str ) -> Option<Vec<Line>> {
    let mut rest = text;
    let mut timestamps = Vec::new();
    while let Some( open ) = rest.strip_prefix( '[' ) {
        let Some( close ) = open.find( ']' ) else { break; };
        let Some( timestamp ) = lrc_timestamp( &open[ ..close ] ) else { break; };
        timestamps.push( timestamp );
        rest = &open[ close + 1.. ];
    }
    if timestamps.is_empty() { return None; }
    Some( timestamps.into_iter().map( |at_ms| Line { text: rest.into(), at_ms: Some( at_ms ), ..Line::default() } ).collect() )
}

fn help_lines( text: &str ) -> Vec<Line> {
    let text = label( text );
    let chars: Vec<char> = text.chars().collect();
    chars.chunks( HELP_WIDTH ).map( |part| line( part.iter().collect::<String>() ) ).collect()
}

#[derive( Debug, Clone, PartialEq )]
pub struct View {
    pub title: String,
    pub status: String,
    pub lines: Vec<Line>,
    /// Diagnostic metadata only: no lyric contents.
    pub diagnostic: String,
}

impl View {
    pub fn idle() -> Self {
        Self { title: "Lyrics".into(), status: "No song playing".into(), lines: vec![ line( "Play a song to show its local lyrics." ), line( "song.mp3 uses song.txt in the same folder." ) ], diagnostic: "idle".into() }
    }

    pub fn publish( &self ) -> Publish {
        Publish::default().text( "title", &label( &self.title ) ).text( "status", &label( &self.status ) ).lines( "lyrics", self.lines.clone() )
    }
}

fn unavailable( title: &str, status: &str, reason: &str, expected: Option<&str> ) -> View {
    let mut lines = vec![ line( "No Lyrics Found" ), line( "" ) ];
    lines.extend( help_lines( reason ) );
    if let Some( path ) = expected {
        lines.push( line( "" ) );
        lines.push( line( "Expected sidecar:" ) );
        // Split before labeling so even unusually long paths remain complete.
        let chars: Vec<char> = path.chars().map( |c| if c.is_control() { ' ' } else { c } ).collect();
        lines.extend( chars.chunks( HELP_WIDTH ).map( |part| line( part.iter().collect::<String>() ) ) );
    }
    lines.extend( [ line( "" ), line( "Save UTF-8 text beside the audio file." ), line( "Use the same filename base with .lrc, or .txt" ), line( "when no LRC file exists; never song.mp3.txt." ), line( "Example: 02 Loser.mp3 -> 02 Loser.lrc" ), line( "Then press Reload, or play the song again." ) ] );
    View { title: label( title ), status: status.into(), lines, diagnostic: format!( "{status}: {}; expected={}", label( reason ), expected.unwrap_or( "(none)" ) ) }
}

fn read_error( title: &str, path: &str, error: &str ) -> View {
    let lower = error.to_ascii_lowercase();
    if lower.contains( "not in the folders" ) || lower.contains( "permission denied" ) || lower.contains( "access denied" ) {
        unavailable( title, "Lyrics access denied", "Allow this music folder in Preferences > Plug-ins > Lyrics. Check filesystem permissions too.", Some( path ) )
    } else if is_missing( error ) {
        unavailable( title, "No Lyrics Found", "The sidecar is missing, or its folder is unavailable.", Some( path ) )
    } else {
        unavailable( title, "Cannot read lyrics", &format!( "Read failed: {error}" ), Some( path ) )
    }
}

pub fn decode_lyrics( bytes: &[u8] ) -> Result<Vec<Line>, String> {
    if bytes.len() > MAX_BYTES { return Err( "The sidecar exceeds the 256 KiB limit.".into() ); }
    let bytes = bytes.strip_prefix( &[ 0xef, 0xbb, 0xbf ] ).unwrap_or( bytes );
    let text = std::str::from_utf8( bytes ).map_err( |_| "Save the sidecar as UTF-8 plain text (not UTF-16 or a document)." )?;
    if text.chars().any( |c| c.is_control() && !matches!( c, '\r' | '\n' | '\t' ) ) { return Err( "The sidecar contains binary/control characters; save UTF-8 plain text.".into() ); }
    let text = text.replace( "\r\n", "\n" ).replace( '\r', "\n" ).replace( '\t', "    " );
    if text.trim().is_empty() { return Ok( Vec::new() ); }
    let mut lines = Vec::new();
    for text in text.lines() {
        for line in lrc_lines( text ).unwrap_or_else( || vec![ line( text ) ] ) {
            if lines.len() == LINES_MAX { return Err( format!( "The sidecar exceeds {LINES_MAX} lines." ) ); }
            if line.text.chars().count() > TEXT_MAX { return Err( format!( "A lyric line exceeds {TEXT_MAX} characters. Add line breaks." ) ); }
            lines.push( line );
        }
    }
    Ok( lines )
}

pub fn load( track: &NowPlaying, mut read: impl FnMut( ReadRequest ) -> Result<FileData, String> ) -> View {
    let title = track.title.as_deref().filter( |title| !title.trim().is_empty() ).or_else( || track.location.as_deref().and_then( |p| Path::new( p ).file_stem()?.to_str() ) ).unwrap_or( "Lyrics" );
    let Some( location ) = track.location.as_deref() else {
        return unavailable( title, "Track location unavailable", "Allow file reading for Lyrics, then play a local audio file.", None );
    };
    let ( lrc, txt ) = match sidecar_paths( location ) {
        Ok( paths ) => paths,
        Err( why ) => return unavailable( title, "No local sidecar", &why, None ),
    };
    let lrc_data = read( ReadRequest { path: lrc.clone(), offset: 0, length: ( MAX_BYTES + 1 ) as u32 } );
    let ( path, data ) = match lrc_data {
        Ok( data ) if data.error.as_deref().is_some_and( is_missing ) => ( txt.clone(), read( ReadRequest { path: txt, offset: 0, length: ( MAX_BYTES + 1 ) as u32 } ) ),
        Err( why ) if is_missing( &why ) => ( txt.clone(), read( ReadRequest { path: txt, offset: 0, length: ( MAX_BYTES + 1 ) as u32 } ) ),
        data => ( lrc, data ),
    };
    let data = match data {
        Ok( data ) => data,
        Err( why ) => return read_error( title, &path, &why ),
    };
    if let Some( error ) = data.error { return read_error( title, &path, &error ); }
    match decode_lyrics( &data.data ) {
        Ok( lines ) if lines.is_empty() => unavailable( title, "No Lyrics Found", "The sidecar is empty.", Some( &path ) ),
        Ok( lines ) => {
            let status = format!( "{} lines - scroll with the mouse wheel", lines.len() );
            View { title: label( title ), status, diagnostic: format!( "loaded {} bytes, {} lines; expected={path}", data.data.len(), lines.len() ), lines }
        }
        Err( why ) => unavailable( title, "Invalid lyrics file", &why, Some( &path ) ),
    }
}

#[derive( Default )]
pub struct Player {
    pub current: Option<NowPlaying>,
    cached: Option<View>,
    stopped: bool,
    paused: bool,
}

impl Player {
    pub fn track( &mut self, track: NowPlaying, read: impl FnMut( ReadRequest ) -> Result<FileData, String> ) -> View {
        let view = load( &track, read );
        self.current = Some( track );
        self.cached = Some( view.clone() );
        self.stopped = false;
        self.paused = false;
        view
    }

    pub fn state( &mut self, state: PlayState ) -> View {
        self.stopped = state == PlayState::Stopped;
        self.paused = state == PlayState::Paused;
        if self.stopped { return View::idle(); }
        let mut view = self.cached.clone().unwrap_or_else( View::idle );
        if state == PlayState::Paused && self.current.is_some() { view.status = format!( "Paused - {}", view.status ); }
        view
    }

    pub fn reload( &mut self, read: impl FnMut( ReadRequest ) -> Result<FileData, String> ) -> View {
        if self.stopped { return View::idle(); }
        match self.current.clone() {
            Some( track ) => {
                let paused = self.paused;
                self.track( track, read );
                self.state( if paused { PlayState::Paused } else { PlayState::Playing } )
            }
            None => View::idle(),
        }
    }
}

#[derive( Debug, Clone, Serialize, Deserialize )]
pub struct DebugEntry {
    pub at_ms: u64,
    pub event: String,
    pub detail: String,
}

#[derive( Default, Debug, Serialize, Deserialize )]
#[serde( default )]
pub struct DebugLog {
    pub entries: Vec<DebugEntry>,
}

impl DebugLog {
    pub fn record( &mut self, enabled: bool, at_ms: u64, event: &str, detail: &str ) -> bool {
        if !enabled { return false; }
        self.entries.push( DebugEntry { at_ms, event: label( event ), detail: label( detail ) } );
        if self.entries.len() > DEBUG_ENTRIES { self.entries.drain( ..self.entries.len() - DEBUG_ENTRIES ); }
        // Unicode can expand to six bytes per character in JSON; cap encoded bytes too.
        while self.entries.len() > 1 && serde_json::to_vec( self ).map_or( true, |s| s.len() > 64 * 1024 ) { self.entries.remove( 0 ); }
        true
    }
}
