use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct PeerInfo {
    pub id: String,
    pub name: String,
    pub ip: Ipv4Addr,
    pub http_port: u16,
    pub ftp_port: Option<u16>,
    #[serde(skip, default = "Instant::now")]
    pub seen: Instant,
}

#[derive(Default, Clone)]
pub struct Peers(Arc<Mutex<HashMap<String, PeerInfo>>>);
impl Peers {
    pub fn update(&self, peer: PeerInfo) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(peer.id.clone(), peer);
    }
    pub fn list(&self) -> Vec<PeerInfo> {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, p| p.seen.elapsed() <= Duration::from_secs(10));
        let mut peers: Vec<_> = map.values().cloned().collect();
        peers.sort_by(|a, b| a.id.cmp(&b.id));
        peers
    }
}
