//! smoltcp packet boundaries. Receive descriptors are returned to VirtIO
//! before dispatch so even a dropped packet cannot leak a receive buffer.
use crate::devices::Dma;
use alloc::{boxed::Box, collections::VecDeque, vec, vec::Vec};
use smoltcp::{
    phy::{self, Device, DeviceCapabilities, Medium},
    time::Instant,
    wire::{
        ArpPacket, ArpRepr, EthernetAddress, EthernetFrame, EthernetProtocol, Icmpv6Packet,
        Icmpv6Repr, IpAddress, IpProtocol, Ipv4Address, Ipv6Address, Ipv6Packet, NdiscRepr,
    },
};
use virtio_drivers::{device::net::VirtIONet, transport::mmio::MmioTransport};

type Card = VirtIONet<Dma, MmioTransport, 16>;

#[derive(Default)]
pub(super) struct Port {
    card: Option<Box<Card>>,
    local: VecDeque<Vec<u8>>,
    pub mac: Option<EthernetAddress>,
    pub local_ip: Option<Ipv4Address>,
    pub local_ip6: Option<Ipv6Address>,
    pub rx: u64,
    pub tx: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub errors: u64,
    // Record observations for ip neigh. The protocol stack owns its own neighbor cache.
    pub neighbors: Vec<(IpAddress, EthernetAddress, u64)>,
}

impl Port {
    pub fn ethernet(transport: MmioTransport) -> virtio_drivers::Result<Self> {
        let mut card = Box::new(Card::new(transport, 2048)?);
        card.disable_interrupts();
        let mac = EthernetAddress(card.mac_address());
        if !mac.is_unicast() || mac.0 == [0; 6] {
            return Err(virtio_drivers::Error::InvalidParam);
        }
        Ok(Self {
            card: Some(card),
            mac: Some(mac),
            ..Self::default()
        })
    }

    fn observe(&mut self, packet: &[u8], millis: u64) {
        let Ok(frame) = EthernetFrame::new_checked(packet) else {
            return;
        };
        let (ip, mac) = match frame.ethertype() {
            EthernetProtocol::Arp => {
                let Ok(ArpRepr::EthernetIpv4 {
                    source_hardware_addr: mac,
                    source_protocol_addr: ip,
                    ..
                }) = ArpPacket::new_checked(frame.payload()).and_then(|p| ArpRepr::parse(&p))
                else {
                    return;
                };
                (IpAddress::Ipv4(ip), mac)
            }
            EthernetProtocol::Ipv6 => {
                let Some((source, _, mac)) = discovery(frame.payload()) else {
                    return;
                };
                (IpAddress::Ipv6(source), mac)
            }
            _ => return,
        };
        if mac != frame.src_addr() || !mac.is_unicast() || ip.is_unspecified() {
            return;
        }
        self.neighbors.retain(|(addr, _, _)| *addr != ip);
        if self.neighbors.len() == 16 {
            self.neighbors.remove(0);
        }
        self.neighbors.push((ip, mac, millis));
    }
}

// Decode only neighbor solicitations and advertisements with a valid checksum,
// the required hop limit and an Ethernet link-layer option.
fn discovery(bytes: &[u8]) -> Option<(Ipv6Address, Ipv6Address, EthernetAddress)> {
    let ip = Ipv6Packet::new_checked(bytes).ok()?;
    if ip.hop_limit() != 255 || ip.next_header() != IpProtocol::Icmpv6 {
        return None;
    }
    let msg = Icmpv6Packet::new_checked(ip.payload()).ok()?;
    let Icmpv6Repr::Ndisc(ndp) = Icmpv6Repr::parse(
        &ip.src_addr(),
        &ip.dst_addr(),
        &msg,
        &phy::ChecksumCapabilities::default(),
    )
    .ok()?
    else {
        return None;
    };
    let (target, raw) = match ndp {
        NdiscRepr::NeighborSolicit {
            target_addr,
            lladdr,
            ..
        }
        | NdiscRepr::NeighborAdvert {
            target_addr,
            lladdr,
            ..
        } => (target_addr, lladdr?),
        _ => return None,
    };
    let smoltcp::wire::HardwareAddress::Ethernet(mac) = raw.parse(Medium::Ethernet).ok()? else {
        return None;
    };
    Some((ip.src_addr(), target, mac))
}

// A switched Ethernet segment does not send a frame back to its ingress
// port. Route self-addressed frames to our own RX queue instead; smoltcp
// still performs ARP or NDP, validates checksums and processes both endpoints.
fn to_self(
    bytes: &[u8],
    mac: Option<EthernetAddress>,
    ip: Option<Ipv4Address>,
    ip6: Option<Ipv6Address>,
) -> bool {
    let Ok(frame) = EthernetFrame::new_checked(bytes) else {
        return false;
    };
    if Some(frame.dst_addr()) == mac {
        return true;
    }
    if frame.ethertype() == EthernetProtocol::Ipv6 {
        return frame.dst_addr().is_multicast()
            && discovery(frame.payload()).is_some_and(|(_, target, _)| Some(target) == ip6);
    }
    if frame.ethertype() != EthernetProtocol::Arp {
        return false;
    }
    matches!(ArpPacket::new_checked(frame.payload()).and_then(|p| ArpRepr::parse(&p)),
             Ok(ArpRepr::EthernetIpv4 { target_protocol_addr, .. }) if Some(target_protocol_addr) == ip)
}

pub(super) struct Rx(Vec<u8>);
pub(super) struct Tx<'a>(&'a mut Port);

impl phy::RxToken for Rx {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0)
    }
}

impl phy::TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let result = if let Some(card) = &mut self.0.card {
            let mut packet = card.new_tx_buffer(len);
            let value = f(packet.packet_mut());
            if to_self(
                packet.packet(),
                self.0.mac,
                self.0.local_ip,
                self.0.local_ip6,
            ) {
                self.0.local.push_back(packet.packet().to_vec());
            } else if card.send(packet).is_err() {
                self.0.errors += 1;
                return value;
            }
            value
        } else {
            let mut packet = vec![0; len];
            let value = f(&mut packet);
            self.0.local.push_back(packet);
            value
        };
        self.0.tx += 1;
        self.0.tx_bytes += len as u64;
        result
    }
}

impl Device for Port {
    type RxToken<'a> = Rx;
    type TxToken<'a> = Tx<'a>;

    fn receive(&mut self, now: Instant) -> Option<(Rx, Tx<'_>)> {
        let bytes = if let Some(packet) = self.local.pop_front() {
            packet
        } else {
            let card = self.card.as_mut()?;
            if !card.can_recv() {
                return None;
            }
            let Ok(buffer) = card.receive() else {
                self.errors += 1;
                return None;
            };
            let data = buffer.packet().to_vec();
            if card.recycle_rx_buffer(buffer).is_err() {
                self.errors += 1;
            }
            self.observe(&data, now.total_millis() as u64);
            data
        };
        self.rx += 1;
        self.rx_bytes += bytes.len() as u64;
        Some((Rx(bytes), Tx(self)))
    }

    fn transmit(&mut self, _: Instant) -> Option<Tx<'_>> {
        if self.card.as_ref().is_some_and(|card| !card.can_send()) || self.local.len() >= 32 {
            return None;
        }
        Some(Tx(self))
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        if self.card.is_some() {
            caps.medium = Medium::Ethernet;
            caps.max_transmission_unit = 1514;
        } else {
            caps.medium = Medium::Ip;
            caps.max_transmission_unit = 1500;
        }
        caps.max_burst_size = Some(16);
        caps
    }
}
