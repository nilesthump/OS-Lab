use super::{millis, unicast, Link, Network, Result, STACK};
use alloc::{format, string::String};
use core::fmt::Write;
use smoltcp::wire::{
    IpAddress, IpVersion,
    IpVersion::{Ipv4, Ipv6},
    Ipv4Cidr, Ipv6Address, Ipv6Cidr,
};

pub const COMMANDS: &[&str] = &[
    "ip", "ifconfig", "route", "arp", "dhclient", "dns", "ping", "ping6", "nslookup", "dig", "ss",
    "netstat", "nc", "curl", "listen", "nettest",
];

pub const HELP: &str = "\
Network: ip [-4|-6] addr|link|route|neigh, ifconfig, route, arp, dhclient, dns
         ping [-4|-6] [-c N] HOST, ping6, dig HOST [A|AAAA], nslookup, ss, netstat
         nc [-6] [-u] HOST PORT [TEXT], curl [-6] [-i] http://HOST[:PORT]/PATH
         nettest [-4|-6]
         listen [stop] tcp|udp PORT [lo|eth0]  (root, echo service)\n";

fn admin() -> Result<()> {
    if crate::identity::uid() == 0 {
        Ok(())
    } else {
        Err("network administration requires root".into())
    }
}

fn port(value: &str) -> Result<u16> {
    value
        .parse()
        .ok()
        .filter(|v| *v != 0)
        .ok_or_else(|| "expected port 1..65535".into())
}

fn address(value: &str) -> Result<IpAddress> {
    value
        .parse::<core::net::IpAddr>()
        .map(IpAddress::from)
        .ok()
        .filter(|ip| unicast(*ip))
        .ok_or_else(|| "expected unicast IP address".into())
}

fn set_family(family: &mut Option<IpVersion>, value: IpVersion) -> Result<()> {
    if family.is_some_and(|f| f != value) {
        return Err("address family mismatch".into());
    }
    *family = Some(value);
    Ok(())
}

fn update<T: Copy + Eq>(old: Option<T>, action: &str, cidr: T) -> Result<Option<T>> {
    match action {
        "del" if old == Some(cidr) => Ok(None),
        "del" => Err("address not assigned".into()),
        "add" if old.is_some() => Err("eth0 has an address; use replace".into()),
        _ => Ok(Some(cidr)),
    }
}

// Only render text in the serial terminal. exchange() preserves binary payloads.
fn text(bytes: &[u8]) -> String {
    let mut output = String::from_utf8_lossy(bytes).into_owned();
    output.retain(|ch| !ch.is_control() || ch == '\n' || ch == '\t');
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

impl Link {
    fn describe(&self, out: &mut String, family: Option<IpVersion>) {
        let state = if self.up { "UP" } else { "DOWN" };
        let _ = writeln!(out, "{}: {state} mtu 1500", self.name);
        if let Some(mac) = self.port.mac {
            let _ = writeln!(out, "    link/ether {mac}");
        }
        if let Some(cidr) = self.addr.filter(|_| family != Some(Ipv6)) {
            let _ = writeln!(
                out,
                "    inet {cidr}{}",
                if self.leased { " dynamic" } else { "" }
            );
        }
        if let Some(cidr) = self.addr6.filter(|_| family != Some(Ipv4)) {
            let _ = writeln!(out, "    inet6 {cidr}");
        }
        let _ = writeln!(
            out,
            "    RX {} packets {} bytes  TX {} packets {} bytes  errors {}",
            self.port.rx, self.port.rx_bytes, self.port.tx, self.port.tx_bytes, self.port.errors
        );
    }

    fn routes(&self, out: &mut String, family: Option<IpVersion>) {
        if let Some(addr) = self.addr.filter(|_| family != Some(Ipv6)) {
            let _ = writeln!(
                out,
                "{} dev {} src {}",
                addr.network(),
                self.name,
                addr.address()
            );
        }
        if let Some(gw) = self.gateway.filter(|_| family != Some(Ipv6)) {
            let _ = writeln!(out, "default via {gw} dev {}", self.name);
        }
        if let Some(cidr) = self.addr6.filter(|_| family != Some(Ipv4)) {
            let prefix = cidr.prefix_len();
            let mask = u128::MAX.checked_shl(128 - prefix as u32).unwrap_or(0);
            let net = Ipv6Address::from(u128::from(cidr.address()) & mask);
            let _ = writeln!(
                out,
                "{net}/{prefix} dev {} src {}",
                self.name,
                cidr.address()
            );
        }
        if let Some(gw) = self.gateway6.filter(|_| family != Some(Ipv4)) {
            let _ = writeln!(out, "default via {gw} dev {}", self.name);
        }
    }
}

impl Network {
    fn both(
        &self,
        family: Option<IpVersion>,
        display: fn(&Link, &mut String, Option<IpVersion>),
    ) -> String {
        let mut out = String::new();
        display(&self.lo, &mut out, family);
        if let Some(eth) = &self.eth {
            display(eth, &mut out, family);
        }
        out
    }

    fn ip(&mut self, args: &[&str]) -> Result<String> {
        let (mut family, args) = match args {
            ["-6", rest @ ..] => (Some(Ipv6), rest),
            ["-4", rest @ ..] => (Some(Ipv4), rest),
            _ => (None, args),
        };
        match args {
            [] | ["a" | "addr" | "address" | "link"] | ["addr" | "address" | "link", "show"] => {
                Ok(self.both(family, Link::describe))
            }
            ["addr" | "link", "show", dev] | ["addr" | "link", "show", "dev", dev] => {
                let mut out = String::new();
                self.link(dev)?.describe(&mut out, family);
                Ok(out)
            }
            ["link", "set", "eth0", flag] | ["link", "set", "dev", "eth0", flag] => {
                admin()?;
                self.eth()?.up = match *flag {
                    "up" => true,
                    "down" => false,
                    _ => return Err("ip link set eth0 up|down".into()),
                };
                Ok(String::new())
            }
            ["addr", action @ ("add" | "replace" | "del"), value, "dev", "eth0"] => {
                admin()?;
                let eth = self.eth()?;
                if value.contains(':') {
                    set_family(&mut family, Ipv6)?;
                    let cidr = value
                        .parse::<Ipv6Cidr>()
                        .map_err(|_| "expected IPv6/prefix")?;
                    let ip = cidr.address();
                    if !unicast(ip) || ip.is_loopback() {
                        return Err("invalid interface address".into());
                    }
                    eth.set_address6(update(eth.addr6, action, cidr)?);
                } else {
                    set_family(&mut family, Ipv4)?;
                    let cidr = value
                        .parse::<Ipv4Cidr>()
                        .map_err(|_| "expected IPv4/prefix")?;
                    let ip = cidr.address();
                    if !unicast(ip) || ip.is_loopback() || cidr.broadcast() == Some(ip) {
                        return Err("invalid interface address".into());
                    }
                    let next = update(eth.addr, action, cidr)?;
                    eth.stop_dhcp();
                    eth.set_address(next);
                }
                Ok(String::new())
            }
            ["route" | "r"] | ["route", "show"] => Ok(self.both(family, Link::routes)),
            ["route", "del", "default"] => {
                admin()?;
                if family == Some(Ipv6) {
                    self.eth()?.route6(None)
                } else {
                    self.eth()?.route(None)
                };
                Ok(String::new())
            }
            ["route", verb @ ("add" | "replace"), "default", "via", gw]
            | ["route", verb @ ("add" | "replace"), "default", "via", gw, "dev", "eth0"] => {
                admin()?;
                let ip = address(gw)?;
                set_family(&mut family, ip.version())?;
                let eth = self.eth()?;
                let (valid, exists) = match ip {
                    IpAddress::Ipv4(v4) => (eth.valid_gateway(v4), eth.gateway.is_some()),
                    IpAddress::Ipv6(v6) => (eth.valid_gateway6(v6), eth.gateway6.is_some()),
                };
                if !valid {
                    return Err("gateway is not on the local subnet".into());
                }
                if *verb == "add" && exists {
                    return Err("default route exists; use replace".into());
                }
                match ip {
                    IpAddress::Ipv4(v4) => eth.route(Some(v4)),
                    IpAddress::Ipv6(v6) => eth.route6(Some(v6)),
                }
                Ok(String::new())
            }
            ["neigh"] | ["neigh", "show"] => {
                let mut out = String::new();
                let now = millis();
                for &(ip, mac, t) in &self.eth()?.port.neighbors {
                    if family.is_some_and(|v| v != ip.version()) {
                        continue;
                    }
                    let _ = writeln!(
                        out,
                        "{ip} dev eth0 lladdr {mac} seen {}s ago",
                        now.saturating_sub(t) / 1000
                    );
                }
                Ok(out)
            }
            _ => Err("ip [-4|-6] {addr|link|route|neigh} [show|add|del|replace]".into()),
        }
    }

    fn http(&mut self, url: &str, headers: bool, family: Option<IpVersion>) -> Result<String> {
        let Some(url) = url.strip_prefix("http://") else {
            return Err("curl: expected http:// URL (TLS unavailable)".into());
        };
        if !url.bytes().all(|b| b.is_ascii_graphic()) || url.len() > 2048 {
            return Err("curl: invalid URL".into());
        }
        let (authority, path) = url.split_once('/').unwrap_or((url, ""));
        let (host, service) = if let Some(inner) = authority.strip_prefix('[') {
            let (literal, suffix) = inner.split_once(']').ok_or("curl: unclosed IPv6 literal")?;
            literal
                .parse::<Ipv6Address>()
                .map_err(|_| "curl: invalid IPv6 address")?;
            let service = if suffix.is_empty() {
                80
            } else {
                port(suffix.strip_prefix(':').ok_or("curl: expected :PORT")?)?
            };
            (literal, service)
        } else {
            match authority.split_once(':') {
                None => (authority, 80),
                Some((_, n)) if n.contains(':') => {
                    return Err("curl: enclose IPv6 literals in brackets".into())
                }
                Some((host, number)) => (host, port(number)?),
            }
        };
        let get = format!("GET /{path} HTTP/1.0\r\nHost: {authority}\r\nConnection: close\r\n\r\n");
        let response = self.exchange(host, service, false, get.as_bytes(), family)?;
        let end = response
            .windows(4)
            .position(|s| s == b"\r\n\r\n")
            .ok_or("invalid HTTP response")?;
        if !response.starts_with(b"HTTP/") {
            return Err("invalid HTTP response".into());
        }
        Ok(text(if headers {
            &response
        } else {
            &response[end + 4..]
        }))
    }

    fn run(&mut self, args: &[&str], input: &str) -> Result<String> {
        match args {
            ["ip", rest @ ..] => self.ip(rest),
            ["ifconfig"] | ["ifconfig", "-a"] => self.ip(&[]),
            ["ifconfig", name] => self.ip(&["addr", "show", name]),
            ["ifconfig", "eth0", flag @ ("up" | "down")] => self.ip(&["link", "set", "eth0", flag]),
            ["ifconfig", "eth0", ip] => self.ip(&["addr", "replace", ip, "dev", "eth0"]),
            ["route"] | ["route", "-n"] | ["netstat", "-r" | "-rn" | "-nr"] => self.ip(&["route"]),
            ["route", "-6"] => self.ip(&["-6", "route"]),
            ["route", "-4"] => self.ip(&["-4", "route"]),
            ["arp"] | ["arp", "-a" | "-n"] => self.ip(&["-4", "neigh"]),
            ["dhclient"] | ["dhclient", "eth0"] => {
                admin()?;
                self.eth()?.acquire()
            }
            ["dns", server] => {
                admin()?;
                self.eth()?.dns = Some(address(server)?);
                Ok(String::new())
            }
            ["dns"] => Ok(format!(
                "nameserver {}\n",
                self.eth()?.dns.ok_or("DNS not configured")?
            )),
            [cmd @ ("ping" | "ping6"), opts @ ..] => {
                let mut family = (*cmd == "ping6").then_some(Ipv6);
                let mut count = 1;
                let mut name = None;
                let mut iter = opts.iter().copied();
                while let Some(arg) = iter.next() {
                    match arg {
                        "-4" => set_family(&mut family, Ipv4)?,
                        "-6" => set_family(&mut family, Ipv6)?,
                        "-c" => {
                            count = iter
                                .next()
                                .and_then(|n| n.parse().ok())
                                .filter(|n| (1..=8).contains(n))
                                .ok_or("ping count must be 1..8")?
                        }
                        n if !n.starts_with('-') && name.is_none() => name = Some(n),
                        _ => return Err("ping [-4|-6] [-c N] HOST".into()),
                    }
                }
                let dst = self.resolve(name.ok_or("missing host")?, family)?;
                self.path(dst)?.ping(dst, count)
            }
            ["dig" | "nslookup", opts @ ..] => {
                let mut family = None;
                let mut name = None;
                let mut short = false;
                for &arg in opts {
                    match arg {
                        "+short" => short = true,
                        "AAAA" | "aaaa" | "-type=AAAA" | "-type=aaaa" | "-6" => {
                            set_family(&mut family, Ipv6)?
                        }
                        "A" | "a" | "-type=A" | "-type=a" | "-4" => set_family(&mut family, Ipv4)?,
                        n if name.is_none() && !n.starts_with('-') => name = Some(n),
                        _ => return Err("dig [+short] HOST [A|AAAA]".into()),
                    }
                }
                let name = name.ok_or("missing host")?;
                let ip = self.resolve(name, family)?;
                let kind = if ip.version() == Ipv6 { "AAAA" } else { "A" };
                if short {
                    Ok(format!("{ip}\n"))
                } else {
                    Ok(format!("{name} {kind} {ip}\n"))
                }
            }
            ["netstat" | "ss", flags @ ..] => {
                let mut udp = false;
                let mut tcp = false;
                let mut listening = false;
                for flag in flags {
                    for ch in flag.strip_prefix('-').ok_or("ss|netstat [-ltuna]")?.chars() {
                        match ch {
                            't' => tcp = true,
                            'u' => udp = true,
                            'l' => listening = true,
                            'n' | 'a' => {}
                            _ => return Err("ss|netstat [-ltuna]".into()),
                        }
                    }
                }
                let mut out = String::from("Proto Local State Queues\n");
                for link in [Some(&*self.lo), self.eth.as_deref()].into_iter().flatten() {
                    link.list_sockets(&mut out, tcp || !udp, udp || !tcp, listening);
                }
                Ok(out)
            }
            ["listen", rest @ ..] => {
                admin()?;
                let stop = rest.starts_with(&["stop"]);
                let rest = if stop { &rest[1..] } else { rest };
                let [protocol @ ("tcp" | "udp"), number, ..] = rest else {
                    return Err("listen [stop] tcp|udp PORT [lo|eth0]".into());
                };
                if rest.len() > 3 {
                    return Err("listen [stop] tcp|udp PORT [lo|eth0]".into());
                }
                let device = rest.get(2).copied().unwrap_or("lo");
                let p = port(number)?;
                self.link(device)?.listen(*protocol == "udp", p, !stop)?;
                Ok(format!(
                    "{protocol} {device}:{p} {}\n",
                    if stop { "stopped" } else { "listening" }
                ))
            }
            [cmd @ ("nc" | "curl"), opts @ ..] => {
                let mut rest = opts;
                let mut family = None;
                let mut udp = false;
                let mut headers = false;
                while let [flag, tail @ ..] = rest {
                    let Some(flags) = flag.strip_prefix('-') else {
                        break;
                    };
                    for ch in flags.chars() {
                        match ch {
                            '4' => set_family(&mut family, Ipv4)?,
                            '6' => set_family(&mut family, Ipv6)?,
                            'u' if *cmd == "nc" => udp = true,
                            'i' if *cmd == "curl" => headers = true,
                            _ => return Err(format!("{cmd}: unknown option {flag}")),
                        }
                    }
                    rest = tail;
                }
                if *cmd == "curl" {
                    let [url] = rest else {
                        return Err("curl [-4|-6] [-i] http://HOST[:PORT]/PATH".into());
                    };
                    return self.http(url, headers, family);
                }
                let [host, number, payload @ ..] = rest else {
                    return Err("nc [-4|-6] [-u] HOST PORT [TEXT]".into());
                };
                let joined = payload.join(" ");
                let bytes = if payload.is_empty() { input } else { &joined };
                Ok(text(&self.exchange(
                    host,
                    port(number)?,
                    udp,
                    bytes.as_bytes(),
                    family,
                )?))
            }
            ["nettest"] | ["nettest", "-4"] => self.lo.self_test(Ipv4),
            ["nettest", "-6"] => self.lo.self_test(Ipv6),
            _ => Err(format!("invalid arguments\n{HELP}")),
        }
    }
}

pub fn command(args: &[&str], input: &str) -> Option<Result<String>> {
    if !COMMANDS.contains(args.first()?) {
        return None;
    }
    let mut lock = STACK.lock();
    Some(match lock.as_mut() {
        Some(net) => net.run(args, input),
        None => Err("network not initialized".into()),
    })
}
