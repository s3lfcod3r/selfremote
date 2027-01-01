//! Wakes a computer in the same network (Wake-on-LAN).

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use crate::assist::normal_mac;

const PORTS: [u16; 2] = [9, 7];

pub fn packet(mac: &str) -> Option<[u8; 102]> {
    let mac = normal_mac(mac)?;
    let mut card = [0u8; 6];
    for (byte, hex) in card.iter_mut().zip(mac.split(':')) {
        *byte = u8::from_str_radix(hex, 16).ok()?;
    }
    let mut packet = [0xFF; 102];
    for place in packet[6..].chunks_mut(6) {
        place.copy_from_slice(&card);
    }
    Some(packet)
}

/// True when the packet left this device. Nobody answers it.
pub fn send(mac: &str) -> bool {
    let Some(packet) = packet(mac) else { return false };
    // With several network cards the general broadcast only takes one of them.
    let mut from: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .iter()
        .filter_map(|card| match card.ip() {
            IpAddr::V4(ip) if !ip.is_loopback() => Some(ip),
            _ => None,
        })
        .collect();
    from.push(Ipv4Addr::UNSPECIFIED);
    let mut is_sent = false;
    for address in from {
        let Ok(socket) = UdpSocket::bind((IpAddr::V4(address), 0)) else { continue };
        if socket.set_broadcast(true).is_err() {
            continue;
        }
        for port in PORTS {
            is_sent |= socket.send_to(&packet, (Ipv4Addr::BROADCAST, port)).is_ok();
        }
    }
    is_sent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_repeats_the_card_sixteen_times() {
        let packet = packet("01:02:03:04:05:06").unwrap();
        assert_eq!(packet[..6], [0xFF; 6]);
        assert!(packet[6..].chunks(6).all(|c| c == [1, 2, 3, 4, 5, 6]) && packet[6..].len() == 96);
        assert!(super::packet("no card").is_none() && !send("no card"));
    }
}
