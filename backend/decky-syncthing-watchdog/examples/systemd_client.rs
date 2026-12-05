use decky_syncthing_watchdog::service::systemctl::{SessionType, Systemctl};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let client = Systemctl::new(SessionType::Session).await?;

    println!("daemon reload:    {:?}", client.daemon_reload().await);
    println!("state unknown:    {:?}", client.state("unknown").await);
    println!("start unknown:    {:?}", client.start("unknown").await);
    println!("stop unknown:     {:?}", client.stop("unknown").await);
    println!("state syncthing:  {:?}", client.state("syncthing").await);
    println!("stop syncthing:   {:?}", client.stop("syncthing").await);
    println!("state syncthing:  {:?}", client.state("syncthing").await);
    println!("start syncthing:  {:?}", client.start("syncthing").await);
    println!("state syncthing:  {:?}", client.state("syncthing").await);
    println!("disable unknown:  {:?}", client.disable("unknown").await);
    println!("disable syncthing:{:?}", client.disable("syncthing").await);
    println!("disable syncthing:{:?}", client.disable("syncthing").await);
    println!("enable unknown:   {:?}", client.enable("unknown").await);
    println!("enable syncthing: {:?}", client.enable("syncthing").await);
    println!("enable syncthing: {:?}", client.enable("syncthing").await);
    println!("disable syncthing: {:?}", client.disable("syncthing").await);

    Ok(())
}
