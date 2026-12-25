//! `--measure-show`: how long the window takes to appear, through the same
//! code path as the shortcut and the menu.

use crate::app::{with_app, App};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{class, msg_send, DefinedClass, MainThreadMarker};
use objc2_app_kit::NSApplication;
use std::time::{Duration, Instant};

/// Time for the window server to report the window as visible.
const SETTLE: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Measurement {
    started: Option<Instant>,
    drawn: Vec<Duration>,
    visible: Vec<Duration>,
}

impl Measurement {
    pub fn begin(&mut self, at: Instant) {
        self.started = Some(at);
    }

    /// The first frame was drawn and handed to the window server.
    pub fn drawn(&mut self) {
        self.drawn.extend(self.started.map(|s| s.elapsed()));
    }

    /// macOS reported that the window is on screen.
    pub fn visible(&mut self) {
        self.visible.extend(self.started.take().map(|s| s.elapsed()));
    }
}

/// Sends pending drawing to the window server now instead of at the end of
/// the current event.
pub fn flush_to_screen() {
    // SAFETY: a class method without arguments, called on the main thread.
    let () = unsafe { msg_send![class!(CATransaction), flush] };
}

pub fn after(delay: Duration, work: impl FnOnce(&App) + Send + 'static) {
    let when = DispatchTime::try_from(delay).expect("a short delay");
    let _ = DispatchQueue::main().after(when, move || with_app(work));
}

pub fn start(rounds: usize) {
    after(SETTLE, move |app| step(app, rounds));
}

fn step(app: &App, left: usize) {
    if left == 0 {
        finish(app);
        return;
    }
    app.toggle();
    after(SETTLE, move |app| {
        app.hide();
        after(SETTLE, move |app| step(app, left - 1));
    });
}

fn finish(app: &App) {
    print(app);
    if !app.ivars().options.stay {
        quit();
    }
}

pub fn print(app: &App) {
    let measurement = app.ivars().measurement.borrow();
    println!("{}", report("drawn and sent to the window server", &measurement.drawn));
    println!("{}", report("reported visible by macOS", &measurement.visible));
}

pub fn quit() {
    let mtm = MainThreadMarker::new().expect("called on the main queue");
    NSApplication::sharedApplication(mtm).terminate(None);
}

fn report(what: &str, times: &[Duration]) -> String {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let mut sorted = times.to_vec();
    sorted.sort();
    match (times.first(), sorted.last()) {
        (Some(first), Some(max)) => format!(
            "{what}: n={} first={:.2} ms median={:.2} ms max={:.2} ms",
            times.len(),
            ms(*first),
            ms(sorted[sorted.len() / 2]),
            ms(*max),
        ),
        _ => format!("{what}: no samples"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_shows_first_median_and_max() {
        let times = [9, 1, 5].map(Duration::from_millis);
        assert_eq!(report("x", &times), "x: n=3 first=9.00 ms median=5.00 ms max=9.00 ms");
        assert_eq!(report("x", &[]), "x: no samples");
    }

    #[test]
    fn a_window_is_counted_as_visible_once_per_show() {
        let mut m = Measurement::default();
        m.visible();
        m.begin(Instant::now());
        m.drawn();
        m.visible();
        m.visible();
        assert_eq!((m.drawn.len(), m.visible.len()), (1, 1));
    }
}
