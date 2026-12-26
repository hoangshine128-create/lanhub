use crate::peers::{PeerInfo, Peers};
use socket2::{Domain, Socket, Type};
use std::{
    io,
    net::{Ipv4Addr, SocketAddrV4, UdpSocket},
    time::{Duration, Instant},
};

pub fn run(me: PeerInfo, peers: Peers) -> io::Result<()> {
    let group = Ipv4Addr::new(239, 255, 42, 99);
    let dest = SocketAddrV4::new(group, 41234);
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, None)?;
    socket.set_reuse_address(true)?;
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, dest.port()).into())?;
    socket.set_multicast_if_v4(&me.ip)?;
    let udp: UdpSocket = socket.into();
    udp.join_multicast_v4(&group, &me.ip)?;
    udp.set_read_timeout(Some(Duration::from_millis(250)))?;
    let packet = serde_json::to_vec(&me)?;
    let mut next = Instant::now();
    let mut buf = [0; 4096];
    loop {
        if Instant::now() >= next {
            if let Err(e) = udp.send_to(&packet, dest) {
                eprintln!("Heartbeat: {e}");
            }
            next = Instant::now() + Duration::from_secs(3);
        }
        match udp.recv_from(&mut buf) {
            Ok((n, src)) => {
                if let Ok(p) = serde_json::from_slice::<PeerInfo>(&buf[..n])
                    && p.id != me.id
                    && src.ip() == p.ip
                {
                    peers.update(p);
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e),
        }
    }
}
