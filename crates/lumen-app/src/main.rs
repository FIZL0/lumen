//! lumen: remote-desktop client for Sunshine and Apollo hosts.

fn main() {
    // Before any Host connection: lumen-proto needs a rustls crypto provider.
    lumen_app::install_tls_provider();
    println!("lumen {}", env!("CARGO_PKG_VERSION"));
}
