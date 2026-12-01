use popamp_lyrics::{ decode_lyrics, load, sidecar_path, DebugLog, Player, DEBUG_ENTRIES, MAX_BYTES };
use popamp_plugin_api::{ FileData, NowPlaying, PlayState, LINES_MAX, TEXT_MAX };

fn song( location: &str ) -> NowPlaying {
    NowPlaying { id: 1, location: Some( location.into() ), title: Some( "Loser".into() ), ..NowPlaying::default() }
}

fn bytes( text: &str ) -> FileData {
    FileData { error: None, data: text.as_bytes().to_vec() }
}

#[test]
fn exact_filename_rule_preserves_spaces_unicode_and_multiple_dots() {
    for ( audio, lyrics ) in [
        ( "/home/michael/Music/3 Doors Down/The Better Life/02 Loser.mp3", "/home/michael/Music/3 Doors Down/The Better Life/02 Loser.txt" ),
        ( "/music/Björk/01. Jóga.live.FLAC", "/music/Björk/01. Jóga.live.txt" ),
        ( "/music/100%20real.mp3", "/music/100%20real.txt" ),
        ( "/music/track", "/music/track.txt" ),
    ] { assert_eq!( sidecar_path( audio ).unwrap(), lyrics ); }
}

#[test]
fn local_file_urls_decode_only_the_path() {
    assert_eq!( sidecar_path( "file:///music/02%20Loser.mp3" ).unwrap(), "/music/02 Loser.txt" );
    assert_eq!( sidecar_path( "file://localhost/music/a%23b.mp3?x=1" ).unwrap(), "/music/a#b.txt" );
    for unsupported in [ "https://example.com/song.mp3", "file://server/music/song.mp3", "", "/music/", "/", "file:///music/%ff.mp3" ] {
        assert!( sidecar_path( unsupported ).is_err(), "{unsupported}" );
    }
}

#[test]
fn utf8_bom_line_endings_tabs_and_stanzas() {
    let lines = decode_lyrics( "\u{feff}First\r\n\r\nJóga\tline\rLast\n".as_bytes() ).unwrap();
    assert_eq!( lines.iter().map( |l| l.text.as_str() ).collect::<Vec<_>>(), [ "First", "", "Jóga    line", "Last" ] );
    assert!( lines.iter().all( |l| l.at_ms.is_none() && l.words.is_empty() ) );
    assert!( decode_lyrics( b" \r\n\t" ).unwrap().is_empty() );
}

#[test]
fn invalid_binary_oversized_and_overlong_content_is_explicit() {
    assert!( decode_lyrics( &[ 0xff, 0xfe ] ).unwrap_err().contains( "UTF-8" ) );
    assert!( decode_lyrics( b"hello\0there" ).unwrap_err().contains( "control" ) );
    assert!( decode_lyrics( &vec![ b'x'; MAX_BYTES + 1 ] ).unwrap_err().contains( "256 KiB" ) );
    assert!( decode_lyrics( "x".repeat( TEXT_MAX + 1 ).as_bytes() ).unwrap_err().contains( "1000" ) );
    assert!( decode_lyrics( "x\n".repeat( LINES_MAX + 1 ).as_bytes() ).unwrap_err().contains( "5000" ) );
    assert!( decode_lyrics( "é".repeat( TEXT_MAX ).as_bytes() ).is_ok() );
}

#[test]
fn requests_one_bounded_read_of_the_exact_sidecar() {
    let view = load( &song( "/music/02 Loser.mp3" ), |request| {
        assert_eq!( request.path, "/music/02 Loser.txt" );
        assert_eq!( request.offset, 0 );
        assert_eq!( request.length, ( MAX_BYTES + 1 ) as u32 );
        Ok( bytes( "first\n\nlast" ) )
    } );
    assert_eq!( view.lines.len(), 3 );
    assert!( view.publish().check().is_ok() );
    assert!( !view.diagnostic.contains( "first" ) );
}

#[test]
fn missing_empty_denied_and_unreadable_are_distinct() {
    for ( error, expected ) in [
        ( "no such file or folder here", "No Lyrics Found" ),
        ( "not in the folders you allowed", "Lyrics access denied" ),
        ( "Permission denied (os error 13)", "Lyrics access denied" ),
        ( "not a file", "Cannot read lyrics" ),
    ] {
        let view = load( &song( "/music/song.mp3" ), |_| Ok( FileData { error: Some( error.into() ), data: vec![] } ) );
        assert_eq!( view.status, expected );
        assert_eq!( view.lines[ 0 ].text, "No Lyrics Found" );
        assert!( view.lines.iter().any( |l| l.text.contains( "/music/song.txt" ) ) );
        assert!( view.publish().check().is_ok() );
    }
    assert_eq!( load( &song( "/music/song.mp3" ), |_| Ok( bytes( "" ) ) ).status, "No Lyrics Found" );
    assert_eq!( load( &song( "/music/song.mp3" ), |_| Err( "I/O error".into() ) ).status, "Cannot read lyrics" );
}

#[test]
fn streams_and_missing_locations_do_not_attempt_reads() {
    let stream = load( &song( "https://radio.example/live" ), |_| panic!( "must not read a stream" ) );
    assert_eq!( stream.status, "No local sidecar" );
    let private = load( &NowPlaying::default(), |_| panic!( "must not read without a location" ) );
    assert_eq!( private.status, "Track location unavailable" );
}

#[test]
fn pause_preserves_stop_clears_reload_and_track_changes_replace() {
    let mut player = Player::default();
    assert_eq!( player.reload( |_| panic!( "idle must not read" ) ).status, "No song playing" );
    player.track( song( "/music/a.mp3" ), |_| Ok( bytes( "A" ) ) );
    assert_eq!( player.state( PlayState::Paused ).lines[ 0 ].text, "A" );
    assert_eq!( player.state( PlayState::Playing ).lines[ 0 ].text, "A" );
    assert_eq!( player.reload( |_| Ok( bytes( "edited" ) ) ).lines[ 0 ].text, "edited" );
    player.state( PlayState::Paused );
    assert!( player.reload( |_| Ok( bytes( "edited" ) ) ).status.starts_with( "Paused - " ) );
    assert_eq!( player.state( PlayState::Stopped ).status, "No song playing" );
    assert_eq!( player.reload( |_| panic!( "stopped must not read" ) ).status, "No song playing" );
    assert_eq!( player.state( PlayState::Playing ).lines[ 0 ].text, "edited" );
    let missing = player.track( song( "/music/b.mp3" ), |_| Ok( FileData { error: Some( "no such file".into() ), data: vec![] } ) );
    assert_eq!( missing.lines[ 0 ].text, "No Lyrics Found" );
    assert!( !missing.lines.iter().any( |l| l.text == "edited" ) );
}

#[test]
fn untrusted_metadata_and_errors_stay_within_publication_bounds() {
    let track = NowPlaying { title: Some( "huge\n".repeat( 1000 ) ), ..song( &format!( "/music/{}.mp3", "界".repeat( 3000 ) ) ) };
    let view = load( &track, |_| Err( "error\n".repeat( 3000 ) ) );
    assert!( view.publish().check().is_ok() );
}

#[test]
fn debug_is_boolean_controlled_and_bounded_in_entries_and_bytes() {
    let mut log = DebugLog::default();
    assert!( !log.record( false, 1, "disabled", "nothing" ) );
    assert!( log.entries.is_empty() );
    for n in 0..200 { log.record( true, n, "track", &"界".repeat( 2000 ) ); }
    assert!( log.entries.len() <= DEBUG_ENTRIES );
    assert!( serde_json::to_vec( &log ).unwrap().len() <= 64 * 1024 );
    assert_eq!( log.entries.last().unwrap().at_ms, 199 );
}
