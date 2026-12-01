use super::{ DebugLog, Player, View };
use extism_pdk::*;
use popamp_plugin_api::{ Done, FileData, NowPlaying, PanelCommand, Publish, ReadRequest, StateChange, Version, VERSION };
use std::cell::RefCell;

#[host_fn]
extern "ExtismHost" {
    fn popamp_read( request: Json<ReadRequest> ) -> Json<FileData>;
    fn popamp_publish( publication: Json<Publish> ) -> Json<Done>;
    fn popamp_state_get() -> String;
    fn popamp_state_set( value: String );
    fn popamp_now() -> Json<u64>;
}

thread_local! {
    static PLAYER: RefCell<Player> = RefCell::new( Player::default() );
    static DEBUG: RefCell<DebugLog> = RefCell::new( DebugLog::default() );
}

fn read( request: ReadRequest ) -> Result<FileData, String> {
    unsafe { popamp_read( Json( request ) ) }.map( |out| out.0 ).map_err( |e| e.to_string() )
}

fn debug( event: &str, detail: &str ) {
    let enabled = config::get( "debug" ).ok().flatten().as_deref() == Some( "true" );
    if !enabled { return; }
    let now = unsafe { popamp_now() }.map( |value| value.0 ).unwrap_or_default();
    DEBUG.with( |log| {
        let mut log = log.borrow_mut();
        log.record( true, now, event, detail );
        if let Ok( json ) = serde_json::to_string( &*log ) {
            // Logging is best effort; failure must never break the Lyrics panel.
            let _ = unsafe { popamp_state_set( json ) };
        }
    } );
}

fn show( event: &str, view: View ) -> FnResult<()> {
    debug( event, &view.diagnostic );
    let result = unsafe { popamp_publish( Json( view.publish() ) )? }.0;
    if let Some( error ) = result.error { return Err( Error::msg( error ).into() ); }
    Ok( () )
}

#[plugin_fn]
pub fn api_version( _: String ) -> FnResult<Json<Version>> {
    Ok( Json( VERSION ) )
}

#[plugin_fn]
pub fn on_load( _: String ) -> FnResult<()> {
    PLAYER.with( |player| *player.borrow_mut() = Player::default() );
    if config::get( "debug" )?.as_deref() == Some( "true" ) {
        let previous = unsafe { popamp_state_get() }.unwrap_or_default();
        let log = serde_json::from_str::<DebugLog>( &previous ).unwrap_or_default();
        DEBUG.with( |stored| *stored.borrow_mut() = log );
    }
    show( "load", View::idle() )
}

#[plugin_fn]
pub fn on_track( Json( track ): Json<NowPlaying> ) -> FnResult<()> {
    let view = PLAYER.with( |player| player.borrow_mut().track( track, read ) );
    show( "track", view )
}

#[plugin_fn]
pub fn on_state( Json( change ): Json<StateChange> ) -> FnResult<()> {
    let view = PLAYER.with( |player| player.borrow_mut().state( change.state ) );
    debug( "state", &format!( "{:?}", change.state ) );
    show( "display", view )
}

#[plugin_fn]
pub fn on_command( Json( command ): Json<PanelCommand> ) -> FnResult<()> {
    if command.command != "reload" { return Ok( () ); }
    let view = PLAYER.with( |player| player.borrow_mut().reload( read ) );
    show( "reload", view )
}
