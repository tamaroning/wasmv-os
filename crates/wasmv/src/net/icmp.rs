//! Internet Control Message Protocol (ICMP).

use super::{
    ip,
    ipv4::{self, Ipv4Header},
    NetState,
};

/// ICMP header
#[allow(unused)]
#[derive(Debug)]
struct IcmpHeader {
    ty: u8,
    code: u8,
    checksum: u16,
}

const ICMP_HEADER_LEN: usize = 4;

impl IcmpHeader {
    /// Parse an ICMP header from a byte slice. It is usually IP datagram.
    fn parse_from(data: &[u8]) -> Option<IcmpHeader> {
        if data.len() < ICMP_HEADER_LEN {
            return None;
        }
        Some(IcmpHeader {
            ty: data[0],
            code: data[1],
            checksum: u16::from_be_bytes([data[2], data[3]]),
        })
    }

    fn ty(&self) -> IcmpType {
        self.ty.into()
    }
}

/// ICMP type
#[derive(Debug)]
enum IcmpType {
    EchoReply = 0,
    EchoRequest = 8,
}

impl From<u8> for IcmpType {
    fn from(val: u8) -> Self {
        match val {
            0 => IcmpType::EchoReply,
            8 => IcmpType::EchoRequest,
            _ => panic!("Unsupported ICMP type: {}", val),
        }
    }
}

pub(crate) async fn icmp_input(state: &NetState, ip_packet: &[u8]) {
    let ip_header = Ipv4Header::parse_from(ip_packet).unwrap();
    let ip_header_len = ip_header.header_len();
    let ip_datagram = &ip_packet[ip_header_len..];

    let Some(icmp_hdr) = IcmpHeader::parse_from(ip_datagram) else {
        tracing::warn!("ICMP packet is too short");
        return;
    };

    // validate checksum
    let checksum = ip::ip_checksum16(ip_datagram, 0);
    if checksum != 0 {
        tracing::warn!("ICMP bad checksum: {}", checksum);
        return;
    }

    match icmp_hdr.ty() {
        IcmpType::EchoReply => {}
        IcmpType::EchoRequest => {
            /*
            let ident = u16::from_be_bytes([
                ip_datagram[ICMP_HEADER_LEN],
                ip_datagram[ICMP_HEADER_LEN + 1],
            ]);
            let seq = u16::from_be_bytes([
                ip_datagram[ICMP_HEADER_LEN + 2],
                ip_datagram[ICMP_HEADER_LEN + 3],
            ]);
            */

            let buf = create_reply_packet(ip_packet);
            assert_eq!(buf.len(), ip_packet.len());

            let state = state.get();
            let state = state.lock().await;
            let _ = state.tun.send(&buf).await;
        }
    }
}

/// Take an IP packet (ICMP EchoReply) and create a reply packet.
fn create_reply_packet(ip_packet: &[u8]) -> Vec<u8> {
    let mut ip_header = ipv4::Ipv4Header::parse_from(ip_packet).unwrap();
    let ip_header_len = ip_header.header_len();
    let ip_datagram = &ip_packet[ip_header_len..];

    let mut buf = Vec::with_capacity(ip_header_len + ip_datagram.len());
    buf.resize(ip_header_len, 0);
    ip_header.sum = 0;

    // TODO: make checksum recalculation better

    // Swap source and destination IP addresses
    std::mem::swap(&mut ip_header.src, &mut ip_header.dst);
    // resize buffer to the size of IP header
    // recalculate IP checksum
    ip_header.write_to(&mut buf);
    buf[10..12].copy_from_slice(&[0, 0]);
    let checksum = ip::ip_checksum16(&buf, 0);
    buf[10..12].copy_from_slice(&checksum.to_be_bytes());

    let mut ip_datagram = ip_datagram.to_vec();
    ip_datagram[0] = IcmpType::EchoReply as u8;
    // recalulate ICMP checksum
    ip_datagram[2..4].copy_from_slice(&[0, 0]);
    let checksum = ip::ip_checksum16(&ip_datagram, 0);
    ip_datagram[2..4].copy_from_slice(&checksum.to_be_bytes());

    // extend buffer with ICMP header and data
    buf.extend_from_slice(&ip_datagram);

    buf
}
