//! Explicit nested development runner for the ONYX Land Wayland server.
//!
//! The installed-session backend (DRM/udev, logind/seat handling) is not part
//! of this runner. `--nested` is required so this test backend is never chosen
//! implicitly as the machine's desktop session.

#![allow(irrefutable_let_patterns)]

mod grabs;
mod handlers;
mod input;
mod state;
mod winit;

use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
use state::OnyxLand;
use std::{ffi::OsString, process::Command};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (nested, launch) = parse_args(std::env::args_os().skip(1))?;
    if !nested {
        println!("Usage: onyx-land --nested [--launch PROGRAM [ARG ...]]");
        println!("Run the Wayland compositor in a development window.");
        return Ok(());
    }

    init_logging();
    let mut event_loop: EventLoop<OnyxLand> = EventLoop::try_new()?;
    let display: Display<OnyxLand> = Display::new()?;
    let mut state = OnyxLand::new(&mut event_loop, display);
    winit::init_winit(&mut event_loop, &mut state)?;

    if let Some((program, args)) = launch {
        // Child programs inherit the compositor socket and connect to ONYX Land.
        unsafe { std::env::set_var("WAYLAND_DISPLAY", &state.socket_name) };
        Command::new(program).args(args).spawn()?;
    }

    event_loop.run(None, &mut state, |_| {})?;
    Ok(())
}

fn parse_args(
    args: impl IntoIterator<Item = OsString>,
) -> Result<(bool, Option<(OsString, Vec<OsString>)>), Box<dyn std::error::Error>> {
    let mut args = args.into_iter();
    let mut nested = false;
    let mut launch = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--nested") if !nested => nested = true,
            Some("--launch") if launch.is_none() => {
                let program = args.next().ok_or("--launch requires a program")?;
                let child_args = args.collect();
                launch = Some((program, child_args));
                break;
            }
            Some("--help") | Some("-h") => {
                return Ok((false, None));
            }
            _ => {
                return Err(
                    format!("unknown or repeated argument: {}", arg.to_string_lossy()).into(),
                );
            }
        }
    }
    Ok((nested, launch))
}

fn init_logging() {
    if let Ok(env_filter) = tracing_subscriber::EnvFilter::try_from_default_env() {
        tracing_subscriber::fmt().with_env_filter(env_filter).init();
    } else {
        tracing_subscriber::fmt().init();
    }
}
