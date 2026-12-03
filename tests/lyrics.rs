use popamp_lyrics::{ decode_lyrics, load, sidecar_path, sidecar_paths, DebugLog, Player, DEBUG_ENTRIES, MAX_BYTES };
use popamp_plugin_api::{ FileData, NowPlaying, PlayState, LINES_MAX, TEXT_MAX };

fn song( location: &str ) -> NowPlaying {
    NowPlaying { id: 1, location: Some( location.into() ), title: Some( "Loser".into() ), ..NowPlaying::default() }
}

fn bytes( text: &str ) -> FileData {
    FileData { error: None, data: text.as_bytes().to_vec() }
}

#[test]
fn exact_filename_rule_prefers_lrc_and_preserves_spaces_unicode_and_multiple_dots() {
    for ( audio, lrc, txt ) in [
        ( "/home/michael/Music/3 Doors Down/The Better Life/02 Loser.mp3", "/home/michael/Music/3 Doors Down/The Better Life/02 Loser.lrc", "/home/michael/Music/3 Doors Down/The Better Life/02 Loser.txt" ),
        ( "/music/Björk/01. Jóga.live.FLAC", "/music/Björk/01. Jóga.live.lrc", "/music/Björk/01. Jóga.live.txt" ),
        ( "/music/100%20real.mp3", "/music/100%20real.lrc", "/music/100%20real.txt" ),
        ( "/music/track", "/music/track.lrc", "/music/track.txt" ),
    ] {
        assert_eq!( sidecar_path( audio ).unwrap(), lrc );
        assert_eq!( sidecar_paths( audio ).unwrap(), ( lrc.into(), txt.into() ) );
    }
}

#[test]
fn local_file_urls_decode_only_the_path() {
    assert_eq!( sidecar_path( "file:///music/02%20Loser.mp3" ).unwrap(), "/music/02 Loser.lrc" );
    assert_eq!( sidecar_path( "file://localhost/music/a%23b.mp3?x=1" ).unwrap(), "/music/a#b.lrc" );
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
fn lrc_timestamps_populate_milliseconds_and_expand_repeated_lines() {
    let lines = decode_lyrics( b"[00:01]One\n[00:02.3]Two\n[01:02.034]Three\n[00:03][00:04.56]Again" ).unwrap();
    assert_eq!(
        lines.iter().map( |line| ( line.text.as_str(), line.at_ms ) ).collect::<Vec<_>>(),
        [ ( "One", Some( 1_000 ) ), ( "Two", Some( 2_300 ) ), ( "Three", Some( 62_034 ) ), ( "Again", Some( 3_000 ) ), ( "Again", Some( 4_560 ) ) ]
    );
    assert!( lines.iter().all( |line| line.words.is_empty() ) );
}

#[test]
fn lrc_colon_centiseconds_keep_a_following_section_label() {
    let lines = decode_lyrics( b"[01:30:31][Verse 1]\n[00:04][00:05:5]Repeat" ).unwrap();
    assert_eq!(
        lines.iter().map( |line| ( line.text.as_str(), line.at_ms ) ).collect::<Vec<_>>(),
        [ ( "[Verse 1]", Some( 90_310 ) ), ( "Repeat", Some( 4_000 ) ), ( "Repeat", Some( 5_500 ) ) ]
    );
}

#[test]
fn malformed_or_non_lrc_brackets_remain_plain_text() {
    let lines = decode_lyrics( b"[ar:Artist]\n[00:60]Bad seconds\n[00:01.1234]Too precise" ).unwrap();
    assert_eq!(
        lines.iter().map( |line| ( line.text.as_str(), line.at_ms ) ).collect::<Vec<_>>(),
        [ ( "[ar:Artist]", None ), ( "[00:60]Bad seconds", None ), ( "[00:01.1234]Too precise", None ) ]
    );
    assert!( decode_lyrics( format!( "[00:01]{}", "x".repeat( TEXT_MAX + 1 ) ).as_bytes() ).is_err() );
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
fn lrc_is_preferred_and_txt_fallback_keeps_timestamps() {
    let lrc = load( &song( "/music/02 Loser.mp3" ), |request| {
        assert_eq!( request.path, "/music/02 Loser.lrc" );
        assert_eq!( request.offset, 0 );
        assert_eq!( request.length, ( MAX_BYTES + 1 ) as u32 );
        Ok( bytes( "[00:01]first" ) )
    } );
    assert_eq!( lrc.lines[ 0 ].at_ms, Some( 1_000 ) );
    let mut reads = Vec::new();
    let txt = load( &song( "/music/02 Loser.mp3" ), |request| {
        reads.push( request.path );
        match reads.len() {
            1 => Ok( FileData { error: Some( "no such file".into() ), data: vec![] } ),
            2 => Ok( bytes( "[00:02]fallback" ) ),
            _ => panic!( "only LRC then TXT may be read" ),
        }
    } );
    assert_eq!( reads, [ "/music/02 Loser.lrc", "/music/02 Loser.txt" ] );
    assert_eq!( txt.lines[ 0 ].at_ms, Some( 2_000 ) );
    assert!( txt.publish().check().is_ok() );
    assert!( !txt.diagnostic.contains( "fallback" ) );
}

#[test]
fn a_denied_lrc_does_not_fall_back_to_txt() {
    let view = load( &song( "/music/02 Loser.mp3" ), |request| {
        assert_eq!( request.path, "/music/02 Loser.lrc" );
        Ok( FileData { error: Some( "permission denied".into() ), data: vec![] } )
    } );
    assert_eq!( view.status, "Lyrics access denied" );
}

#[test]
fn an_invalid_lrc_does_not_fall_back_to_txt() {
    let view = load( &song( "/music/02 Loser.mp3" ), |request| {
        assert_eq!( request.path, "/music/02 Loser.lrc" );
        Ok( FileData { error: None, data: vec![ 0xff ] } )
    } );
    assert_eq!( view.status, "Invalid lyrics file" );
}

#[test]
fn missing_empty_denied_and_unreadable_are_distinct() {
    for ( error, expected, path ) in [
        ( "no such file or folder here", "No Lyrics Found", "/music/song.txt" ),
        ( "not in the folders you allowed", "Lyrics access denied", "/music/song.lrc" ),
        ( "Permission denied (os error 13)", "Lyrics access denied", "/music/song.lrc" ),
        ( "not a file", "Cannot read lyrics", "/music/song.lrc" ),
    ] {
        let view = load( &song( "/music/song.mp3" ), |_| Ok( FileData { error: Some( error.into() ), data: vec![] } ) );
        assert_eq!( view.status, expected );
        assert_eq!( view.lines[ 0 ].text, "No Lyrics Found" );
        assert!( view.lines.iter().any( |l| l.text.contains( path ) ) );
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
