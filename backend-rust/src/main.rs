use std::io;

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    decky_syncthing_backend::build_plugin().run().await
}
