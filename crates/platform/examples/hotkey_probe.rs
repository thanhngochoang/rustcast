//! Reports whether a shortcut can be registered, optionally holding it.
//! Usage: `hotkey_probe [seconds to hold] [shortcut, such as ⌥Space]`

use objc2::MainThreadMarker;
use rustcast_platform::hotkey::{HotKey, Shortcut};

fn main() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let seconds = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let shortcut: Shortcut = std::env::args()
        .nth(2)
        .map_or(Ok(Shortcut::default()), |text| text.parse())
        .expect("a usable shortcut");
    let first = HotKey::register(shortcut, mtm, || {});
    println!("register: {:?}", first.as_ref().map(|_| "ok"));
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    let held = first.is_ok();
    drop(first);
    if held {
        let again = HotKey::register(shortcut, mtm, || {});
        println!("register after release: {:?}", again.map(|_| "ok"));
    }
}
