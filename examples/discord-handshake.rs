//! Read-only native QA: handshake with Discord desktop without announcing any activity.
//! cargo run --locked --example discord-handshake -- <public ToneBox application ID>
#[allow(dead_code)]
#[path = "../src/presence_ipc.rs"]
mod ipc;
fn main() -> std::process::ExitCode {
    let id = std::env::args().nth(1).unwrap_or_default();
    if !(17..=20).contains(&id.len())
        || id.starts_with('0')
        || !id.bytes().all(|b| b.is_ascii_digit())
        || id.parse::<u64>().is_err()
    {
        eprintln!("Pass only the public Discord application ID (digits), not a token.");
        return std::process::ExitCode::FAILURE;
    }
    match ipc::Session::connect(&id) {
        Ok(_) => {
            println!(
                "Discord desktop sent READY. No track, profile picture, or activity was sent."
            );
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("No READY for this application ID from Discord desktop: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
