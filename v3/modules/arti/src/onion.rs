//! The node's onion service, served by arti: streams to the virtual port 3333
//! go to the node's loopback port; anything else is refused. The service's key
//! stays in arti's keystore under the module's folder, so the address stays the
//! same across restarts.

use arti_client::TorClient;
use futures::StreamExt;
use safelog::DisplayRedacted;
use std::net::SocketAddr;
use tor_cell::relaycell::msg::{Connected, End};
use tor_hsservice::{HsNickname, RunningOnionService, StreamRequest, config::OnionServiceConfigBuilder};
use tor_proto::stream::IncomingStreamRequest;
use tor_rtcompat::PreferredRuntime;

/// FROZEN with the address record: the virtual port of a node's onion service.
pub(crate) const ONION_PORT: u16 = 3333;

/// The service's name in arti's keystore.
const NICKNAME: &str = "n333-node";

/// Starts the service; returns it (dropping it stops it) and its address.
///
/// # Errors
/// When arti cannot start it.
pub(crate) fn launch(client: &TorClient<PreferredRuntime>, forward: SocketAddr) -> Result<(std::sync::Arc<RunningOnionService>, String), String> {
    let nickname: HsNickname = NICKNAME.parse().map_err(|e| format!("{e}"))?;
    let config = OnionServiceConfigBuilder::default().nickname(nickname).build().map_err(|e| e.to_string())?;
    let (service, requests) = client.launch_onion_service(config).map_err(|e| e.to_string())?.ok_or("the onion service is turned off")?;
    let onion = service.onion_address().ok_or("the onion service has no address yet")?;
    let address = format!("{}:{ONION_PORT}", onion.display_unredacted());
    tokio::spawn(async move {
        let mut streams = tor_hsservice::handle_rend_requests(requests);
        while let Some(req) = streams.next().await {
            tokio::spawn(forward_one(req, forward));
        }
    });
    Ok((service, address))
}

async fn forward_one(req: StreamRequest, to: SocketAddr) {
    let wanted = matches!(req.request(), IncomingStreamRequest::Begin(b) if b.port().get() == ONION_PORT);
    if !wanted {
        let _ = req.reject(End::new_misc()).await;
        return;
    }
    let Ok(mut node) = tokio::net::TcpStream::connect(to).await else {
        let _ = req.reject(End::new_misc()).await;
        return;
    };
    if let Ok(mut tor) = req.accept(Connected::new_empty()).await {
        let _ = tokio::io::copy_bidirectional(&mut tor, &mut node).await;
    }
}
