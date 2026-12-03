//! Runs the actual WASM through the pinned host's permission and event machinery.
use popamp_plugins::api::{ NowPlaying, PlayState, Publish };
use popamp_plugins::events::Listener;
use popamp_plugins::host::{ Access, Plugin };
use std::collections::HashMap;
use std::path::{ Path, PathBuf };
use std::sync::{ mpsc, Arc };
use std::time::Duration;

fn receive( rx: &mpsc::Receiver<Publish> ) -> Publish {
    let value = rx.recv_timeout( Duration::from_secs( 15 ) ).expect( "WASM publication timed out" );
    value.check().expect( "valid host publication" );
    value
}

fn start( runtime: &Path, folders: Vec<PathBuf>, state: &Path, debug: bool ) -> ( Arc<Plugin>, Listener, mpsc::Receiver<Publish> ) {
    let settings = HashMap::from( [ ( "debug".into(), debug.to_string() ) ] );
    let access = Access { folders, state: Some( state.into() ), ..Access::default() };
    let plugin = Arc::new( Plugin::load( runtime, &settings, &Default::default(), access ).expect( "manifest, panel and WASM load" ) );
    assert!( plugin.panel().unwrap().resize_step.is_some(), "panel must resize" );
    let ( tx, rx ) = mpsc::channel();
    let listener = plugin.listener( Box::new( move |p| { tx.send( p ).unwrap(); } ) ).expect( "event listener" );
    assert_eq!( receive( &rx ).texts[ "status" ], "No song playing" );
    ( plugin, listener, rx )
}

fn track( listener: &Listener, path: &Path, id: u64 ) {
    listener.track( NowPlaying { id, location: Some( path.to_string_lossy().into() ), title: Some( format!( "Track {id}" ) ), ..NowPlaying::default() } );
}

fn main() {
    let runtime = PathBuf::from( std::env::args().nth( 1 ).expect( "runtime path" ) );
    let temp = std::env::temp_dir().join( format!( "popamp-lyrics-host-{}", std::process::id() ) );
    std::fs::create_dir_all( temp.join( "music" ) ).unwrap();
    let music = temp.join( "music" );
    let state = temp.join( "state.json" );
    let ( plugin, listener, rx ) = start( &runtime, vec![ music.clone(), PathBuf::from( "/home/michael/Music" ) ], &state, true );
    let audio = music.join( "sp ace.é.mp3" );
    let sidecar = audio.with_extension( "lrc" );
    std::fs::write( &sidecar, "\u{feff}[00:01.200]first\r\n\r\n[00:03]last\r\n" ).unwrap();
    track( &listener, &audio, 1 );
    let p = receive( &rx );
    assert_eq!( p.lines[ "lyrics" ].iter().map( |l| l.text.as_str() ).collect::<Vec<_>>(), [ "first", "", "last" ] );
    assert_eq!( p.lines[ "lyrics" ].iter().map( |l| l.at_ms ).collect::<Vec<_>>(), [ Some( 1_200 ), None, Some( 3_000 ) ] );
    println!( "PASS: actual WASM LRC priority read, Unicode/spaces/BOM/CRLF, timed LRC and stanza preservation" );
    listener.state( PlayState::Paused );
    assert_eq!( receive( &rx ).lines[ "lyrics" ], p.lines[ "lyrics" ] );
    std::fs::write( &sidecar, "edited" ).unwrap();
    listener.command( "reload" );
    let reloaded = receive( &rx );
    assert_eq!( reloaded.lines[ "lyrics" ][ 0 ].text, "edited" );
    assert!( reloaded.texts[ "status" ].starts_with( "Paused - " ) );
    listener.state( PlayState::Stopped );
    assert_eq!( receive( &rx ).texts[ "status" ], "No song playing" );
    listener.command( "reload" );
    assert_eq!( receive( &rx ).texts[ "status" ], "No song playing" );
    let fallback = music.join( "fallback.mp3" );
    std::fs::write( fallback.with_extension( "txt" ), "[00:02]TXT fallback" ).unwrap();
    track( &listener, &fallback, 7 );
    let fallback = receive( &rx );
    assert_eq!( fallback.lines[ "lyrics" ][ 0 ].text, "TXT fallback" );
    assert_eq!( fallback.lines[ "lyrics" ][ 0 ].at_ms, Some( 2_000 ) );
    println!( "PASS: pause, Reload via on_command, stop and stopped Reload" );
    for ( name, bytes, status ) in [
        ( "empty", Vec::new(), "No Lyrics Found" ),
        ( "invalid", vec![ 0xff, 0xfe ], "Invalid lyrics file" ),
        ( "oversize", vec![ b'x'; 256 * 1024 + 1 ], "Invalid lyrics file" ),
        ( "long-line", vec![ b'x'; 1001 ], "Invalid lyrics file" ),
        ( "many-lines", "x\n".repeat( 5001 ).into_bytes(), "Invalid lyrics file" ),
    ] {
        let audio = music.join( format!( "{name}.mp3" ) );
        std::fs::write( audio.with_extension( "txt" ), bytes ).unwrap();
        track( &listener, &audio, 2 );
        assert_eq!( receive( &rx ).texts[ "status" ], status, "{name}" );
        println!( "PASS: real-host {name} sidecar" );
    }
    track( &listener, &music.join( "missing.mp3" ), 3 );
    let missing = receive( &rx );
    assert_eq!( missing.texts[ "status" ], "No Lyrics Found" );
    assert!( missing.lines[ "lyrics" ].iter().any( |l| l.text.contains( "same filename base" ) ) );
    std::fs::write( temp.join( "denied.txt" ), "must not read" ).unwrap();
    track( &listener, &temp.join( "denied.mp3" ), 4 );
    assert_eq!( receive( &rx ).texts[ "status" ], "Lyrics access denied" );
    println!( "PASS: missing instructions and host-enforced folder denial" );
    listener.track( NowPlaying { id: 5, location: Some( "https://example.invalid/stream".into() ), ..NowPlaying::default() } );
    assert_eq!( receive( &rx ).texts[ "status" ], "No local sidecar" );
    let example = Path::new( "/home/michael/Music/3 Doors Down/The Better Life/02 Loser.mp3" );
    if example.with_extension( "txt" ).is_file() {
        track( &listener, example, 6 );
        let real = receive( &rx );
        assert!( real.texts[ "status" ].contains( "lines - scroll" ) );
        println!( "PASS: supplied 02 Loser.txt loaded through the real sandbox ({} lines)", real.lines[ "lyrics" ].len() );
    }
    for id in 100..150 { track( &listener, &audio, id ); }
    track( &listener, &music.join( "final-missing.mp3" ), 150 );
    loop {
        let p = receive( &rx );
        if p.texts[ "title" ] == "Track 150" {
            assert_eq!( p.texts[ "status" ], "No Lyrics Found" );
            break;
        }
    }
    assert!( !plugin.is_off() );
    let log: serde_json::Value = serde_json::from_slice( &std::fs::read( &state ).expect( "debug file written by host" ) ).unwrap();
    assert!( log[ "entries" ].as_array().is_some_and( |entries| !entries.is_empty() && entries.len() <= 80 ) );
    println!( "PASS: rapid track changes, no stale final lyrics, boolean debug writes bounded JSON history" );
    drop( listener );
    let disabled = temp.join( "disabled.json" );
    let ( plugin, listener, rx ) = start( &runtime, vec![ music.clone() ], &disabled, false );
    track( &listener, &audio, 1 );
    receive( &rx );
    assert!( !disabled.exists(), "debug=false must not write plugin state" );
    assert!( !plugin.is_off() );
    drop( listener );
    println!( "PASS: debug=false writes no debug state" );
    // Only this process's isolated fixture directory is removed.
    std::fs::remove_dir_all( &temp ).unwrap();
    println!( "All real-host/WASM checks passed." );
}
