//! IPv4 packet handling

use super::{ipv4, NetState};

/// A function that is run as a separate thread to poll IP packets.
/// TODO: move this to ip.rs?
pub async fn ip_input(state: NetState) -> ! {
    // TODO: better shutdown handling by masking SIGKILL.

    // The maximum size of an IP packet is 65535 bytes.
    let mut buf = [0; 65536];
    loop {
        let len = {
            let state_ = state.get();
            let state = state_.lock().await;

            // Wait for data to be available (non-blocking)
            //state.tun.readable().await.unwrap();

            // Now try to receive data
            match state.tun.recv(&mut buf).await {
                Ok(len) => len,
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    // This shouldn't happen with readable() check, but handle it anyway
                    continue;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => {
                    // Interrupted by signal, continue polling
                    continue;
                }
                Err(ref e) => {
                    panic!("Failed to receive IP packet: {}", e);
                }
            }
        };

        let ip_packet = &buf[..len];

        match get_ip_version(ip_packet) {
            Some(IpVersion::V4) => {
                ipv4::ipv4_input(&state, ip_packet).await;
            }
            Some(IpVersion::V6) => {
                tracing::warn!("IPv6 is not supported. Dropping packet");
            }
            None => {
                tracing::warn!("Bad IP version. Dropping packet");
            }
        }
    }
}

/// IP versions
pub enum IpVersion {
    V4,
    V6,
}

/// Get the IP version from the IP packet or IP header
pub fn get_ip_version(ip_packet: &[u8]) -> Option<IpVersion> {
    if ip_packet.is_empty() {
        return None;
    }
    match ip_packet[0] >> 4 {
        4 => Some(IpVersion::V4),
        6 => Some(IpVersion::V6),
        _ => None,
    }
}

/// Calculate the IP checksum for the given data.
/// For IPv4, data should be the IP header.
pub fn ip_checksum16(mut data: &[u8], init: u32) -> u16 {
    let mut sum = init;
    let mut count = data.len();
    while count > 1 {
        sum += u16::from_be_bytes([data[0], data[1]]) as u32;
        data = &data[2..];
        count -= 2;
    }
    if count > 0 {
        sum += data[0] as u32;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// IP protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum IpProtocol {
    /// Hot-potato
    HopPotato = 0,
    /// ICMP
    Icmp = 1,
    /// IGMP
    Igmp = 2,
    /// Gateway-to-Gateway
    Ggp = 3,
    /// IP-in-IP
    IpInIp = 4,
    /// Internet Stream Protocol
    Sp = 5,
    /// TCP
    Tcp = 6,
    /// UDP
    Udp = 17,
    /// ICMP for IPv6
    Icmpv6 = 58,
}

impl From<u8> for IpProtocol {
    fn from(val: u8) -> Self {
        match val {
            1 => IpProtocol::Icmp,
            2 => IpProtocol::Igmp,
            3 => IpProtocol::Ggp,
            4 => IpProtocol::IpInIp,
            5 => IpProtocol::Sp,
            6 => IpProtocol::Tcp,
            17 => IpProtocol::Udp,
            58 => IpProtocol::Icmpv6,
            // TODO: should not panic
            _ => panic!("Unsupported IP protocol: {}", val),
        }
    }
}

impl std::fmt::Display for IpProtocol {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            IpProtocol::HopPotato => write!(f, "Hot-potato"),
            IpProtocol::Icmp => write!(f, "ICMP"),
            IpProtocol::Igmp => write!(f, "IGMP"),
            IpProtocol::Ggp => write!(f, "GGP"),
            IpProtocol::IpInIp => write!(f, "IP-in-IP"),
            IpProtocol::Sp => write!(f, "SP"),
            IpProtocol::Tcp => write!(f, "TCP"),
            IpProtocol::Udp => write!(f, "UDP"),
            IpProtocol::Icmpv6 => write!(f, "ICMPv6"),
            _ => write!(f, "Unknown IP Protocol"),
        }
    }
}
