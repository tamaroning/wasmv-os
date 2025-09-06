use crate::net::icmp;

use super::{ip, NetState};

/// IPv4 header
#[allow(unused)]
#[derive(Clone)]
pub(crate) struct Ipv4Header<'a> {
    /// Version and header length
    pub vhl: u8,
    /// Type of service
    pub tos: u8,
    /// Total length (header + data)
    pub total: u16,
    /// Identification
    pub id: u16,
    /// Fragment offset (13 bits) + flags (3 bits)
    pub offset: u16,
    /// Time to live
    pub ttl: u8,
    /// Protocol
    pub protocol: u8,
    /// Header checksum
    pub sum: u16,
    /// Source address
    pub src: u32,
    /// Destination address
    pub dst: u32,
    /// Options
    pub options: &'a [u8],
}

impl<'a> Ipv4Header<'a> {
    pub fn parse_from(data: &'a [u8]) -> Option<Ipv4Header<'a>> {
        if data.len() < 20 {
            return None;
        }

        let vhl = data[0];
        let tos = data[1];
        let total = u16::from_be_bytes([data[2], data[3]]);
        let id = u16::from_be_bytes([data[4], data[5]]);
        let offset = u16::from_be_bytes([data[6], data[7]]);
        let ttl = data[8];
        let protocol = data[9];
        let sum = u16::from_be_bytes([data[10], data[11]]);
        let src = u32::from_be_bytes([data[12], data[13], data[14], data[15]]);
        let dst = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);

        let len = usize::from(vhl & 0x0f) * 4;
        let options = &data[20..len];
        Some(Ipv4Header {
            vhl,
            tos,
            total,
            id,
            offset,
            ttl,
            protocol,
            sum,
            src,
            dst,
            options,
        })
    }

    pub fn version(&self) -> u8 {
        self.vhl >> 4
    }

    pub fn header_len(&self) -> usize {
        (self.vhl & 0x0f) as usize * 4
    }

    pub fn offset(&self) -> u16 {
        self.offset & 0x1fff
    }

    pub fn flags(&self) -> u8 {
        ((self.offset & 0xe000) >> 13) as u8
    }

    pub fn dont_fragment(&self) -> bool {
        self.flags() & 0x02 != 0
    }

    pub fn more_fragments(&self) -> bool {
        self.flags() & 0x01 != 0
    }

    pub fn ttl(&self) -> u8 {
        self.ttl
    }

    pub fn protocol(&self) -> ip::IpProtocol {
        ip::IpProtocol::from(self.protocol)
    }

    pub fn src(&self) -> Ipv4Address {
        Ipv4Address(self.src)
    }

    pub fn dst(&self) -> Ipv4Address {
        Ipv4Address(self.dst)
    }

    /// Write the header to the given buffer
    /// TODO: we can calculate checksum here
    pub fn write_to(&self, data: &mut [u8]) {
        // write everything as big-endian
        data[0] = self.vhl;
        data[1] = self.tos;
        data[2..4].copy_from_slice(&self.total.to_be_bytes());
        data[4..6].copy_from_slice(&self.id.to_be_bytes());
        data[6..8].copy_from_slice(&self.offset.to_be_bytes());
        data[8] = self.ttl;
        data[9] = self.protocol;
        data[10..12].copy_from_slice(&self.sum.to_be_bytes());
        data[12..16].copy_from_slice(&self.src.to_be_bytes());
        data[16..20].copy_from_slice(&self.dst.to_be_bytes());
        data[20..].copy_from_slice(self.options);
    }
}

impl std::fmt::Debug for Ipv4Header<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let version = self.version();
        let header_len = self.header_len();
        let tos = self.tos;
        let total = self.total;
        let id = self.id;
        let offset = self.offset();
        let df = self.dont_fragment();
        let mf = self.more_fragments();
        let ttl = self.ttl();
        let protocol = self.protocol();
        let sum = self.sum;
        let src = self.src();
        let dst = self.dst();
        write!(
            f,
            "version={}, header_len={}, tos={}, total={}, id={}, offset={} df={}, mf={}, ttl={}, protocol={}, sum={}, src={}, dst={}, option_len={}",
            version, header_len, tos, total, id, offset, df, mf, ttl, protocol, sum, src, dst,
            self.options.len()
        )
    }
}

/// IPv4 address
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub struct Ipv4Address(u32);

impl Ipv4Address {
    /*
    pub const fn parse_from(s: &str) -> Ipv4Address {
        let bytes = s.as_bytes();
        let mut parts = [0u8; 4];
        let mut part_index = 0;
        let mut value = 0u8;

        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'.' {
                if part_index >= 3 {
                    panic!("Too many parts in IPv4 address");
                }
                parts[part_index] = value;
                part_index += 1;
                value = 0;
            } else if b >= b'0' && b <= b'9' {
                let digit = b - b'0';
                value = value * 10 + digit;
            } else {
                panic!("Invalid character in IPv4 address");
            }
            i += 1;
        }

        parts[part_index] = value;
        if part_index != 3 {
            panic!("Too few parts in IPv4 address");
        }

        Ipv4Address(u32::from_be_bytes(parts))
    }
    */
}

impl From<[u8; 4]> for Ipv4Address {
    fn from(octets: [u8; 4]) -> Self {
        Ipv4Address(u32::from_be_bytes(octets))
    }
}

impl std::fmt::Display for Ipv4Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let octets = self.0.to_be_bytes();
        write!(f, "{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3])
    }
}

impl std::fmt::Debug for Ipv4Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let octets = self.0.to_be_bytes();
        write!(f, "{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3])
    }
}

/// Take an IP packet and pass its payload to the appropriate transport layer protocol
pub async fn ipv4_input(state: &NetState, ip_packet: &[u8]) {
    let Some(ip_hdr) = Ipv4Header::parse_from(ip_packet) else {
        tracing::error!("IP header is too short");
        return;
    };
    if ip_packet.len() < ip_hdr.total as usize {
        tracing::error!("IP datagram is too short");
        return;
    }
    if ip_hdr.version() != 4 {
        tracing::error!("IPv4 is only supported");
        return;
    }
    // Check checksum
    let actual = ip::ip_checksum16(&ip_packet[0..ip_hdr.header_len()], 0);
    if actual != 0 {
        tracing::error!("checksum mismatch: expected 0, but got 0x{:04x}", actual);
        return;
    }

    // do not support fragmented packets for now
    if ip_hdr.more_fragments() || ip_hdr.offset() != 0 {
        tracing::error!("fragmented packets are not supported");
        return;
    }

    tracing::debug!("IPv4 packet: {:?}", ip_hdr);
    let datagram = &ip_packet[ip_hdr.header_len()..];
    let protocol = ip_hdr.protocol();

    // pass datagram to transport layer protocol
    match protocol {
        // TODO: TCP, UTP, ICMP, etc.
        ip::IpProtocol::Icmp => {
            // ICMP is a network layer protocol, so we pass the whole IP packet
            icmp::icmp_input(state, ip_packet).await;
        }
        _ => {
            tracing::warn!("Unsupported protocol: {:?}", protocol);
        }
    };
}
