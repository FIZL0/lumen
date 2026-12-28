//! lumen: remote-desktop client for Sunshine and Apollo hosts.
//!
//! * `lumen`: the app window (Linux, Windows, macOS).
//! * `lumen live-check <host[:port]> [--seconds N] …`: stream without a window and print fps and latency
//!   (see `scripts/live-check.sh`).
//! * `lumen --lab`: the UI lab, the app window against fake Hosts with the Lab window beside it (`lumen_app::lab`).

// Windows: no console window beside the app. Debug builds keep theirs, for the log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    lumen_app::console::attach_parent();
    // Before any Host connection: lumen-proto needs a rustls crypto provider.
    lumen_app::install_tls_provider();
    let level = match std::env::var("LUMEN_LOG").as_deref() {
        Ok("error") => tracing::Level::ERROR,
        Ok("info") => tracing::Level::INFO,
        Ok("debug") => tracing::Level::DEBUG,
        Ok("trace") => tracing::Level::TRACE,
        _ => tracing::Level::WARN,
    };
    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(std::io::stderr)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("live-check") => live_check(&args[1..]),
        Some("connect") => match args.get(1) {
            Some(host) => window(Some(host.clone())),
            None => {
                eprintln!("usage: lumen connect <name, uniqueid or address of a paired Host>");
                ExitCode::FAILURE
            }
        },
        Some("--lab") => lab(),
        Some("--version") => {
            println!("lumen {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("--help" | "-h") => {
            println!(
                "lumen {}\n\nusage: lumen\n       lumen --lab   (the UI lab: fake Hosts, phone and desktop layout)\n       {}",
                env!("CARGO_PKG_VERSION"),
                lumen_app::live_check::USAGE.trim_start_matches("usage: ")
            );
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("lumen: unknown argument {other} (try --help)");
            ExitCode::FAILURE
        }
        None => window(None),
    }
}

fn live_check(args: &[String]) -> ExitCode {
    let args = match lumen_app::live_check::LiveCheckArgs::parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("live-check: tokio runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(lumen_app::live_check::run(args)) {
        Ok(summary) => {
            println!("live-check OK: {summary}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("live-check FAILED: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn window(connect: Option<String>) -> ExitCode {
    match lumen_app::shell::run(connect) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lumen: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn lab() -> ExitCode {
    match lumen_app::shell::run_lab() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lumen --lab: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn lab() -> ExitCode {
    eprintln!("lumen: the UI lab runs on desktop builds only");
    ExitCode::FAILURE
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn window(_connect: Option<String>) -> ExitCode {
    // Phones start the shell from their app (shell::mobile); this binary only offers the live check there.
    eprintln!("lumen: no desktop window on this platform");
    ExitCode::FAILURE
}
