//! rustCast: a keyboard-first launcher that lives in the menu bar.

mod app;
mod catalog;
mod icons;
mod measure;
#[cfg(debug_assertions)]
mod snapshot;
mod style;
mod ui;
mod views;

use app::Options;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use std::process::ExitCode;

/// Name and version; the number comes from the workspace `Cargo.toml`.
pub const VERSION: &str = concat!("rustCast ", env!("CARGO_PKG_VERSION"));
/// Where releases are published; empty if there is no such place.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const USAGE: &str = "Usage: rustcast [--version] [--measure-show [times [--stay]]]";
const DEFAULT_ROUNDS: usize = 20;

fn parse(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options::default();
    match args.next().as_deref() {
        None => {}
        Some("--measure-show") => {
            let rounds = match args.next() {
                None => DEFAULT_ROUNDS,
                Some(n) => n.parse().ok().filter(|n| (1..=1000).contains(n)).ok_or(USAGE)?,
            };
            options.measure_show = Some(rounds);
            options.stay = match args.next().as_deref() {
                None => false,
                Some("--stay") => true,
                Some(_) => return Err(USAGE.into()),
            };
        }
        #[cfg(debug_assertions)]
        Some("--snapshot") => options.snapshot = Some(args.next().ok_or(USAGE)?.into()),
        Some(_) => return Err(USAGE.into()),
    }
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    Ok(options)
}

fn main() -> ExitCode {
    if std::env::args().skip(1).eq(["--version"]) {
        println!("{VERSION}");
        return ExitCode::SUCCESS;
    }
    let options = match parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    let mtm = MainThreadMarker::new().expect("main runs on the main thread");
    let application = NSApplication::sharedApplication(mtm);
    // The bundle also says so (LSUIElement); this covers running it directly.
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let offscreen = options.offscreen();
    app::install(mtm, options);
    // Pictures can be drawn where no window server announces the launch.
    if offscreen {
        app::with_app(app::App::start);
    }
    application.run();
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rounds(args: &[&str]) -> Result<(Option<usize>, bool), String> {
        parse(args.iter().map(ToString::to_string)).map(|o| (o.measure_show, o.stay))
    }

    #[test]
    fn arguments_are_checked() {
        assert_eq!(rounds(&[]), Ok((None, false)));
        assert_eq!(rounds(&["--measure-show"]), Ok((Some(DEFAULT_ROUNDS), false)));
        assert_eq!(rounds(&["--measure-show", "5"]), Ok((Some(5), false)));
        assert_eq!(rounds(&["--measure-show", "5", "--stay"]), Ok((Some(5), true)));
        for bad in [&["--measure-show", "0"][..], &["--nope"], &["--measure-show", "5", "x"]] {
            assert!(rounds(bad).is_err(), "{bad:?}");
        }
    }
}
