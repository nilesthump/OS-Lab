//! A manually polled IPv4 stack with a virtual Ethernet NIC and an independent
//! local IP queue. No host socket APIs or synthetic ICMP replies are used.
mod cli;
mod device;
mod socket;

use crate::arch::{idle_hint, millis};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use device::Port;
use smoltcp::{
    iface::{Config, Interface, PollIngressSingleResult, SocketHandle, SocketSet},
    socket::dhcpv4,
    time::Instant,
    wire::{HardwareAddress, IpAddress, Ipv4Address, Ipv4Cidr},
};
use spin::Mutex;
use virtio_drivers::transport::mmio::MmioTransport;

pub use cli::{command, COMMANDS, HELP};
type Result<T> = core::result::Result<T, String>;
static STACK: Mutex<Option<Network>> = Mutex::new(None);

struct Network {
    lo: Box<Link>,
    eth: Option<Box<Link>>,
    unavailable: String,
}

struct Link {
    name: &'static str,
    port: Port,
    iface: Interface,
    sockets: SocketSet<'static>,
    listeners: Vec<socket::Listener>,
    next_port: u16,
    up: bool,
    addr: Option<Ipv4Cidr>,
    gateway: Option<Ipv4Address>,
    dns: Option<Ipv4Address>,
    dhcp: Option<SocketHandle>,
    leased: bool,
}

fn now() -> Instant {
    Instant::from_millis(millis() as i64)
}

fn unicast(ip: Ipv4Address) -> bool {
    IpAddress::Ipv4(ip).is_unicast() && ip.octets()[0] != 0
}

impl Link {
    fn new(name: &'static str, mut port: Port, addr: Ipv4Cidr) -> Box<Self> {
        let hardware = port
            .mac
            .map_or(HardwareAddress::Ip, HardwareAddress::Ethernet);
        let mut config = Config::new(hardware);
        config.random_seed = millis() ^ u32::from(addr.address()) as u64;
        let iface = Interface::new(config, &mut port, now());
        let mut link = Box::new(Self {
            name,
            port,
            iface,
            sockets: SocketSet::new(vec![]),
            listeners: Vec::new(),
            next_port: (millis() as u16) | 49152,
            up: true,
            addr: None,
            gateway: None,
            dns: None,
            dhcp: None,
            leased: false,
        });
        link.set_address(Some(addr));
        link
    }

    fn set_address(&mut self, cidr: Option<Ipv4Cidr>) {
        if self.addr == cidr {
            return;
        }
        self.addr = cidr;
        self.port.local_ip = cidr.map(|addr| addr.address());
        self.port.neighbors.clear();
        self.iface.update_ip_addrs(|addrs| {
            addrs.clear();
            if let Some(cidr) = cidr {
                let _ = addrs.push(cidr.into());
            }
        });
        if self.gateway.is_some_and(|ip| !self.valid_gateway(ip)) {
            self.route(None);
        }
    }

    fn valid_gateway(&self, ip: Ipv4Address) -> bool {
        unicast(ip)
            && self.addr.is_some_and(|a| {
                a.contains_addr(&ip) && ip != a.address() && Some(ip) != a.broadcast()
            })
    }

    fn route(&mut self, ip: Option<Ipv4Address>) {
        let routes = self.iface.routes_mut();
        routes.remove_default_ipv4_route();
        self.gateway = ip.filter(|addr| routes.add_default_ipv4_route(*addr).is_ok());
    }

    fn pump(&mut self) {
        if !self.up {
            return;
        }
        let timestamp = now();
        // Keep the shell responsive even if the receive queue is never empty.
        for _ in 0..16 {
            if self
                .iface
                .poll_ingress_single(timestamp, &mut self.port, &mut self.sockets)
                == PollIngressSingleResult::None
            {
                break;
            }
        }
        self.echo();
        self.iface
            .poll_egress(timestamp, &mut self.port, &mut self.sockets);
        if let Some(handle) = self.dhcp {
            match self.sockets.get_mut::<dhcpv4::Socket>(handle).poll() {
                Some(dhcpv4::Event::Configured(c)) if unicast(c.address.address()) => {
                    let (address, router, dns) =
                        (c.address, c.router, c.dns_servers.first().copied());
                    self.set_address(Some(address));
                    self.route(router.filter(|ip| self.valid_gateway(*ip)));
                    self.dns = dns.filter(|ip| unicast(*ip));
                    self.leased = true;
                }
                Some(dhcpv4::Event::Deconfigured) if self.leased => {
                    self.set_address(None);
                    self.dns = None;
                    self.leased = false;
                }
                _ => {}
            }
        }
    }

    fn stop_dhcp(&mut self) {
        if let Some(h) = self.dhcp.take() {
            self.sockets.remove(h);
        }
        self.leased = false;
    }

    fn acquire(&mut self) -> Result<String> {
        if !self.up {
            return Err("eth0 is down".into());
        }
        if self.leased {
            return Ok(format!("DHCP bound {}\n", self.addr.ok_or("lease lost")?));
        }
        self.stop_dhcp();
        self.dhcp = Some(self.sockets.add(dhcpv4::Socket::new()));
        let end = millis() + 3500;
        while millis() < end {
            self.pump();
            if self.leased {
                return Ok(format!("DHCP bound {}\n", self.addr.ok_or("lease lost")?));
            }
            idle_hint();
        }
        self.stop_dhcp();
        Err("DHCP timeout; previous static configuration retained".into())
    }
}

impl Network {
    fn eth(&mut self) -> Result<&mut Link> {
        self.eth
            .as_deref_mut()
            .ok_or_else(|| self.unavailable.clone())
    }

    fn link(&mut self, name: &str) -> Result<&mut Link> {
        match name {
            "lo" => Ok(&mut self.lo),
            "eth0" => self.eth(),
            _ => Err(format!("unknown network interface: {name}")),
        }
    }

    fn path(&mut self, target: Ipv4Address) -> Result<&mut Link> {
        if !unicast(target) {
            return Err("expected unicast IPv4 address".into());
        }
        if target.is_loopback() {
            return Ok(&mut self.lo);
        }
        let eth = self.eth()?;
        if !eth.up {
            return Err("eth0 is down".into());
        }
        let local = eth.addr.ok_or("eth0 has no address")?;
        if Some(target) == local.broadcast()
            || (!local.contains_addr(&target) && eth.gateway.is_none())
        {
            return Err("network unreachable".into());
        }
        Ok(eth)
    }

    fn resolve(&mut self, name: &str) -> Result<Ipv4Address> {
        if name.eq_ignore_ascii_case("localhost") {
            return Ok(Ipv4Address::LOCALHOST);
        }
        if let Ok(ip) = name.parse() {
            return Ok(ip);
        }
        if name.len() > 253
            || name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        {
            return Err("invalid host name".into());
        }
        let server = self.eth()?.dns.ok_or("no DNS server configured")?;
        self.path(server)?.lookup(name, server)
    }

    fn exchange(&mut self, host: &str, port: u16, udp: bool, bytes: &[u8]) -> Result<Vec<u8>> {
        let ip = self.resolve(host)?;
        self.path(ip)?.request(ip, port, udp, bytes)
    }
}

pub fn init(transport: Option<MmioTransport>) {
    let mut network = Network {
        lo: Link::new(
            "lo",
            Port::default(),
            Ipv4Cidr::new(Ipv4Address::LOCALHOST, 8),
        ),
        eth: None,
        unavailable: "eth0: no VirtIO NIC attached".into(),
    };
    if let Some(transport) = transport {
        match Port::ethernet(transport) {
            Ok(port) => {
                let mut link = Link::new(
                    "eth0",
                    port,
                    Ipv4Cidr::new(Ipv4Address::new(10, 0, 2, 15), 24),
                );
                link.route(Some(Ipv4Address::new(10, 0, 2, 2)));
                link.dns = Some(Ipv4Address::new(10, 0, 2, 3));
                network.eth = Some(link);
            }
            Err(e) => network.unavailable = format!("eth0: VirtIO failed: {e:?}"),
        }
    }
    *STACK.lock() = Some(network);
}

pub fn poll() {
    if let Some(mut guard) = STACK.try_lock() {
        if let Some(network) = guard.as_mut() {
            network.lo.pump();
            if let Some(eth) = network.eth.as_mut() {
                eth.pump();
            }
        }
    }
}

/// One TCP stream (half-close on send) or one UDP datagram and its response.
/// Data is binary; caller copies in/out of the active user address space.
pub fn exchange(host: &str, port: u16, udp: bool, bytes: &[u8]) -> Result<Vec<u8>> {
    STACK
        .lock()
        .as_mut()
        .ok_or("network not initialized")?
        .exchange(host, port, udp, bytes)
}
