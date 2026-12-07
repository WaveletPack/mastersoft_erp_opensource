fn main() {
    #[cfg(feature = "web")]
    dioxus::launch(campus_app::App);

    #[cfg(all(feature = "server", not(feature = "web")))]
    {
        // The full server entrypoint is wired in `server.rs` once the API layer
        // is in place.
        println!("CampusRS server entrypoint");
    }
}
