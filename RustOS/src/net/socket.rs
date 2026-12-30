//! Bounded, synchronous operations for the shell and U-mode request ABI.
//! No client or error path leaves a socket behind in a shared SocketSet.
use super::{idle_hint, millis, Link, Result};
use alloc::{format, string::String, vec, vec::Vec};
use core::fmt::Write;
use smoltcp::{
    iface::SocketHandle,
    phy::ChecksumCapabilities,
    socket::{dns, icmp, tcp, udp, AnySocket},
    time::Duration,
    wire::{
        DnsQueryType, Icmpv4Packet, Icmpv4Repr, Icmpv6Packet, Icmpv6Repr, IpAddress, IpEndpoint,
        IpVersion, Ipv4Address, Ipv6Address,
    },
};

fn tcp_socket() -> tcp::Socket<'static> {
    let buffer = || tcp::SocketBuffer::new(vec![0; 8192]);
    let mut socket = tcp::Socket::new(buffer(), buffer());
    socket.set_ack_delay(None);
    socket.set_timeout(Some(Duration::from_secs(15)));
    socket
}

fn udp_socket() -> udp::Socket<'static> {
    let buffer = || udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 4], vec![0; 4096]);
    udp::Socket::new(buffer(), buffer())
}

pub(super) struct Listener {
    udp: bool,
    port: u16,
    handle: SocketHandle,
}

impl Link {
    fn ephemeral(&mut self) -> u16 {
        // At most eight listeners, with only one pending client per call.
        loop {
            self.next_port = 49152 + (self.next_port.wrapping_add(1) & 16383);
            if !self.listeners.iter().any(|s| s.port == self.next_port) {
                return self.next_port;
            }
        }
    }

    fn transact<S: AnySocket<'static>, T>(
        &mut self,
        socket: S,
        timeout_ms: u64,
        mut step: impl FnMut(&mut S) -> Result<Option<T>>,
    ) -> Result<T> {
        let h = self.sockets.add(socket);
        let end = millis() + timeout_ms;
        let result = loop {
            self.pump();
            match step(self.sockets.get_mut::<S>(h)) {
                Ok(Some(value)) => break Ok(value),
                Err(e) => break Err(e),
                Ok(None) if millis() >= end => break Err("network timeout".into()),
                Ok(None) => idle_hint(),
            }
        };
        self.pump(); // Flush a final ACK before releasing the endpoint.
        self.sockets.remove(h);
        result
    }

    pub fn lookup(
        &mut self,
        name: &str,
        server: IpAddress,
        version: IpVersion,
    ) -> Result<IpAddress> {
        let mut socket = dns::Socket::new(&[server], vec![]);
        let record = match version {
            IpVersion::Ipv4 => DnsQueryType::A,
            IpVersion::Ipv6 => DnsQueryType::Aaaa,
        };
        let query = socket
            .start_query(self.iface.context(), name, record)
            .map_err(|_| "invalid DNS name")?;
        self.transact(socket, 3200, |dns| match dns.get_query_result(query) {
            Ok(list) => {
                let Some(ip) = list.iter().find(|ip| ip.version() == version) else {
                    return Err("empty DNS response".into());
                };
                Ok(Some(*ip))
            }
            Err(dns::GetQueryResultError::Pending) => Ok(None),
            Err(_) => Err("DNS lookup failed".into()),
        })
    }

    pub fn ping(&mut self, dst: IpAddress, count: u16) -> Result<String> {
        let checksum = ChecksumCapabilities::default();
        let mut output = format!("PING {dst} (32 bytes)\n");
        let mut received = 0;
        let v6_pair = match dst {
            IpAddress::Ipv6(remote) => Some((self.iface.get_source_address_ipv6(&remote), remote)),
            IpAddress::Ipv4(_) => None,
        };
        let ident = self.ephemeral();
        for seq_no in 1..=count {
            let buffer =
                || icmp::PacketBuffer::new(vec![icmp::PacketMetadata::EMPTY; 2], vec![0; 256]);
            let mut socket = icmp::Socket::new(buffer(), buffer());
            socket
                .bind(icmp::Endpoint::Ident(ident))
                .map_err(|_| "cannot bind ICMP")?;
            let start = millis();
            let mut payload = [0x55; 32];
            payload[..8].copy_from_slice(&start.to_be_bytes());
            if let Some((local, remote)) = v6_pair {
                let request = Icmpv6Repr::EchoRequest {
                    ident,
                    seq_no,
                    data: &payload,
                };
                let bytes = socket
                    .send(request.buffer_len(), dst)
                    .map_err(|_| "ICMPv6 send failed")?;
                request.emit(
                    &local,
                    &remote,
                    &mut Icmpv6Packet::new_unchecked(bytes),
                    &checksum,
                );
            } else {
                let request = Icmpv4Repr::EchoRequest {
                    ident,
                    seq_no,
                    data: &payload,
                };
                let bytes = socket
                    .send(request.buffer_len(), dst)
                    .map_err(|_| "ICMP send failed")?;
                request.emit(&mut Icmpv4Packet::new_unchecked(bytes), &checksum);
            }
            let reply = self.transact(socket, 1200, |socket| {
                let Ok((bytes, source)) = socket.recv() else {
                    return Ok(None);
                };
                if source != dst {
                    return Ok(None);
                }
                let matched = if let Some((local, remote)) = v6_pair {
                    Icmpv6Packet::new_checked(bytes).is_ok_and(|packet| {
                        matches!(Icmpv6Repr::parse(&remote,&local,&packet,&checksum),
                            Ok(Icmpv6Repr::EchoReply{ident:id,seq_no:seq,data})
                                if id==ident && seq==seq_no && data==payload)
                    })
                } else {
                    Icmpv4Packet::new_checked(bytes).is_ok_and(|packet| {
                        matches!(Icmpv4Repr::parse(&packet,&checksum),
                            Ok(Icmpv4Repr::EchoReply{ident:id,seq_no:seq,data})
                                if id==ident && seq==seq_no && data==payload)
                    })
                };
                Ok(matched.then(|| millis() - start))
            });
            if let Ok(elapsed) = reply {
                received += 1;
                let _ = writeln!(
                    output,
                    "32 bytes from {dst}: icmp_seq={seq_no} time={elapsed} ms"
                );
            } else {
                let _ = writeln!(output, "icmp_seq={seq_no} timed out");
            }
        }
        let _ = writeln!(
            output,
            "{count} transmitted, {received} received, {}% packet loss",
            100 * (count - received) / count
        );
        if received == 0 {
            Err(output)
        } else {
            Ok(output)
        }
    }

    pub fn request(
        &mut self,
        dst: IpAddress,
        port: u16,
        datagram: bool,
        data: &[u8],
    ) -> Result<Vec<u8>> {
        if port == 0 {
            return Err("invalid port".into());
        }
        let remote = IpEndpoint::new(dst, port);
        let local = self.ephemeral();
        if datagram {
            let limit = match dst {
                IpAddress::Ipv4(_) => 1472,
                IpAddress::Ipv6(_) => 1452,
            };
            if data.len() > limit {
                return Err("UDP payload exceeds MTU".into());
            }
            let mut s = udp_socket();
            s.bind(local).map_err(|_| "cannot bind UDP")?;
            s.send_slice(data, remote).map_err(|_| "UDP send failed")?;
            return self.transact(s, 2200, |socket| {
                if let Ok((bytes, peer)) = socket.recv() {
                    if peer.endpoint == remote {
                        return Ok(Some(bytes.to_vec()));
                    }
                }
                Ok(None)
            });
        }
        let mut socket = tcp_socket();
        socket
            .connect(self.iface.context(), remote, local)
            .map_err(|_| "TCP connect failed")?;
        let mut sent = 0;
        let mut response = Vec::new();
        let mut finished_send = false;
        self.transact(socket, 4500, |socket| {
            if !finished_send && socket.can_send() {
                sent += socket
                    .send_slice(&data[sent..])
                    .map_err(|_| "TCP send failed")?;
                if sent == data.len() {
                    socket.close(); // Half-close, then read until the remote FIN.
                    finished_send = true;
                }
            }
            while socket.can_recv() {
                socket
                    .recv(|buf| {
                        if response.len() + buf.len() > 65536 {
                            return (0, Err("TCP response exceeds 64 KiB"));
                        }
                        response.extend_from_slice(buf);
                        (buf.len(), Ok(()))
                    })
                    .map_err(|_| "TCP receive failed")??;
            }
            if socket.state() == tcp::State::Closed {
                return Err("TCP connection refused or reset".into());
            }
            if finished_send && !socket.may_recv() {
                return Ok(Some(core::mem::take(&mut response)));
            }
            Ok(None)
        })
    }

    pub fn listen(&mut self, udp: bool, port: u16, start: bool) -> Result<()> {
        let index = self
            .listeners
            .iter()
            .position(|l| l.udp == udp && l.port == port);
        if !start {
            let listener = self.listeners.remove(index.ok_or("not listening")?);
            self.sockets.remove(listener.handle);
            return Ok(());
        }
        if index.is_some() || self.listeners.len() >= 8 || (udp && (port == 67 || port == 68)) {
            return Err("port reserved, in use or listener limit reached".into());
        }
        let handle = if udp {
            let mut socket = udp_socket();
            socket.bind(port).map_err(|_| "cannot bind UDP")?;
            self.sockets.add(socket)
        } else {
            let mut socket = tcp_socket();
            socket.listen(port).map_err(|_| "cannot listen TCP")?;
            self.sockets.add(socket)
        };
        self.listeners.push(Listener { udp, port, handle });
        Ok(())
    }

    pub fn echo(&mut self) {
        for l in &self.listeners {
            if l.udp {
                let s = self.sockets.get_mut::<udp::Socket>(l.handle);
                if let Ok((request, peer)) = s.recv() {
                    let reply = request.to_vec();
                    let _ = s.send_slice(&reply, peer.endpoint);
                }
                continue;
            }
            let s = self.sockets.get_mut::<tcp::Socket>(l.handle);
            if !s.is_open() {
                let _ = s.listen(l.port);
            }
            if s.can_recv() && s.can_send() {
                let mut scratch = [0; 512];
                let len = scratch.len().min(s.send_capacity() - s.send_queue());
                if let Ok(n) = s.recv_slice(&mut scratch[..len]) {
                    let _ = s.send_slice(&scratch[..n]);
                }
            }
            if s.state() == tcp::State::CloseWait && !s.can_recv() {
                s.close();
            }
        }
    }

    pub fn list_sockets(&self, output: &mut String, tcp: bool, udp: bool, listening: bool) {
        for l in &self.listeners {
            if (l.udp && !udp) || (!l.udp && !tcp) {
                continue;
            }
            if l.udp {
                let socket = self.sockets.get::<udp::Socket>(l.handle);
                let _ = writeln!(
                    output,
                    "udp  {}:{} UNCONN rx={} tx={}",
                    self.name,
                    l.port,
                    socket.recv_queue(),
                    socket.send_queue()
                );
            } else {
                let socket = self.sockets.get::<tcp::Socket>(l.handle);
                if listening && !socket.is_listening() {
                    continue;
                }
                let _ = writeln!(
                    output,
                    "tcp  {}:{} {} rx={} tx={}",
                    self.name,
                    l.port,
                    socket.state(),
                    socket.recv_queue(),
                    socket.send_queue()
                );
            }
        }
        if udp && self.dhcp.is_some() {
            let _ = writeln!(output, "udp  {}:68 DHCP", self.name);
        }
    }

    pub fn self_test(&mut self, version: IpVersion) -> Result<String> {
        let target = match version {
            IpVersion::Ipv4 => IpAddress::Ipv4(Ipv4Address::LOCALHOST),
            IpVersion::Ipv6 => IpAddress::Ipv6(Ipv6Address::LOCALHOST),
        };
        self.ping(target, 1)?;
        for udp in [false, true] {
            let port = self.ephemeral();
            self.listen(udp, port, true)?;
            let message = b"rustos\x00loopback\n";
            let reply = self.request(target, port, udp, message);
            self.listen(udp, port, false)?;
            if reply? != message {
                return Err("loopback payload mismatch".into());
            }
        }
        Ok(match version {
            IpVersion::Ipv4 => "lo: PASS ICMP TCP UDP\n",
            IpVersion::Ipv6 => "lo: PASS ICMPv6 TCP UDP (::1)\n",
        }
        .into())
    }
}
