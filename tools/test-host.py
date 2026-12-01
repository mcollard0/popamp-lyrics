#!/usr/bin/env python3
"""Compile the check against an existing pinned host source, without changing it."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

parser = argparse.ArgumentParser();
parser.add_argument( "host_source", type=Path );
parser.add_argument( "--target-dir", type=Path );
args = parser.parse_args();
root = Path( __file__ ).resolve().parent.parent;
host = args.host_source.resolve();
work = root / "target" / "host-check";
work.mkdir( parents=True, exist_ok=True );
manifest = "\n".join( [
    '[package]', 'name = "lyrics-host-check"', 'version = "0.1.0"', 'edition = "2021"',
    '[dependencies]', 'popamp-plugins = { path = ' + json.dumps( str( host / "crates/popamp-plugins" ) ) + ' }', 'serde_json = "1"',
    '[[bin]]', 'name = "lyrics-host-check"', 'path = ' + json.dumps( str( root / "tools/host-check.rs" ) ),
    '[profile.release]', 'lto = "thin"', 'codegen-units = 4', '',
] );
( work / "Cargo.toml" ).write_text( manifest );
# Seed with the host lockfile, then allow Cargo to add only this harness root.
shutil.copy2( host / "Cargo.lock", work / "Cargo.lock" );
env = os.environ.copy();
if args.target_dir: env[ "CARGO_TARGET_DIR" ] = str( args.target_dir.resolve() );
subprocess.run( [ "cargo", "build", "--offline", "--release", "-j", "8", "--manifest-path", str( work / "Cargo.toml" ) ], env=env, check=True );
lock = tomllib.loads( ( work / "Cargo.lock" ).read_text() );
api = [ p for p in lock[ "package" ] if p[ "name" ] == "popamp-plugin-api" ];
assert len( api ) == 1 and api[ 0 ][ "source" ].endswith( "#d09c22db1d58d82cfb39768f2bc2c309fe9e1656" ), "Host API revision changed";
target = Path( env.get( "CARGO_TARGET_DIR", str( work / "target" ) ) );
subprocess.run( [ str( target / "release/lyrics-host-check" ), str( root / "dist/lyrics" ) ], env=env, check=True );
