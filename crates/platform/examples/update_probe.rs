//! Prints where the latest release of a repository is.
//! Usage: `update_probe https://github.com/<owner>/<name>`

fn main() {
    let repository = std::env::args().nth(1).expect("a repository address");
    println!("{:?}", rustcast_platform::update::latest_release(&repository));
}
