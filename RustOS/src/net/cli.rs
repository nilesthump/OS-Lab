use super::{millis, unicast, Link, Network, Result, STACK};
use alloc::{format, string::String};
use core::fmt::Write;
use smoltcp::wire::{Ipv4Address, Ipv4Cidr};

pub const COMMANDS: &[&str] = &[
    "ip", "ifconfig", "route", "arp", "dhclient", "dns", "ping", "nslookup", "dig", "ss",
    "netstat", "nc", "curl", "listen", "nettest",
];

pub const HELP: &str = "\
Network: ip addr|link|route|neigh, ifconfig, route, arp, dhclient, dns
         ping [-c N] HOST, nslookup HOST, dig HOST, ss, netstat, nettest
         nc [-u] HOST PORT [TEXT], curl [-i] http://HOST[:PORT]/PATH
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

fn address(value: &str) -> Result<Ipv4Address> {
    value
        .parse()
        .ok()
        .filter(|ip| unicast(*ip))
        .ok_or_else(|| "expected unicast IPv4 address".into())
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
    fn describe(&self, out: &mut String) {
        let state = if self.up { "UP" } else { "DOWN" };
        let _ = writeln!(out, "{}: {state} mtu 1500", self.name);
        if let Some(mac) = self.port.mac {
            let _ = writeln!(out, "    link/ether {mac}");
        }
        if let Some(cidr) = self.addr {
            let _ = writeln!(
                out,
                "    inet {cidr}{}",
                if self.leased { " dynamic" } else { "" }
            );
        }
        let _ = writeln!(
            out,
            "    RX {} packets {} bytes  TX {} packets {} bytes  errors {}",
            self.port.rx, self.port.rx_bytes, self.port.tx, self.port.tx_bytes, self.port.errors
        );
    }

    fn routes(&self, out: &mut String) {
        if let Some(addr) = self.addr {
            let _ = writeln!(
                out,
                "{} dev {} src {}",
                addr.network(),
                self.name,
                addr.address()
            );
        }
        if let Some(gw) = self.gateway {
            let _ = writeln!(out, "default via {gw} dev {}", self.name);
        }
    }
}

impl Network {
    fn both(&self, display: fn(&Link, &mut String)) -> String {
        let mut out = String::new();
        display(&self.lo, &mut out);
        if let Some(eth) = &self.eth {
            display(eth, &mut out);
        }
        out
    }

    fn ip(&mut self, args: &[&str]) -> Result<String> {
        match args {
            [] | ["a" | "addr" | "address" | "link"] | ["addr" | "address" | "link", "show"] => {
                Ok(self.both(Link::describe))
            }
            ["addr" | "link", "show", dev] | ["addr" | "link", "show", "dev", dev] => {
                let mut out = String::new();
                self.link(dev)?.describe(&mut out);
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
                let cidr = value.parse::<Ipv4Cidr>().map_err(|_| "expected IPv4/prefix")?;
                let ip = cidr.address();
                if !unicast(ip) || ip.is_loopback() || cidr.broadcast() == Some(ip) {
                    return Err("invalid interface address".into());
                }
                let eth = self.eth()?;
                let new = match *action {
                    "del" if eth.addr == Some(cidr) => None,
                    "del" => return Err("address not assigned".into()),
                    "add" if eth.addr.is_some() => return Err("eth0 has an address; use replace".into()),
                    _ => Some(cidr),
                };
                eth.stop_dhcp();
                eth.set_address(new);
                Ok(String::new())
            }
            ["route" | "r"] | ["route", "show"] => Ok(self.both(Link::routes)),
            ["route", "del", "default"] => {
                admin()?;
                self.eth()?.route(None);
                Ok(String::new())
            }
            ["route", verb @ ("add" | "replace"), "default", "via", gw]
            | ["route", verb @ ("add" | "replace"), "default", "via", gw, "dev", "eth0"] => {
                admin()?;
                let ip = address(gw)?;
                let eth = self.eth()?;
                if !eth.valid_gateway(ip) {
                    return Err("gateway is not on the local subnet".into());
                }
                if *verb == "add" && eth.gateway.is_some() {
                    return Err("default route exists; use replace".into());
                }
                eth.route(Some(ip));
                Ok(String::new())
            }
            ["neigh"] | ["neigh", "show"] => {
                let mut out = String::new();
                let now = millis();
                for &(ip, mac, t) in &self.eth()?.port.neighbors {
                    let _ = writeln!(out, "{ip} dev eth0 lladdr {mac} seen {}s ago", now.saturating_sub(t) / 1000);
                }
                Ok(out)
            }
            _ => Err("ip {addr|link|route|neigh} show; ip addr replace IP/PREFIX dev eth0; ip link set eth0 up|down; ip route replace default via IP".into()),
        }
    }

    fn http(&mut self, url: &str, headers: bool) -> Result<String> {
        let Some(url) = url.strip_prefix("http://") else {
            return Err("curl: expected http:// URL (TLS unavailable)".into());
        };
        if !url.bytes().all(|b| b.is_ascii_graphic()) || url.len() > 2048 {
            return Err("curl: invalid URL".into());
        }
        let (authority, path) = url.split_once('/').unwrap_or((url, ""));
        let (host, service) = match authority.split_once(':') {
            None => (authority, 80),
            Some((host, number)) => (host, port(number)?),
        };
        let get = format!("GET /{path} HTTP/1.0\r\nHost: {authority}\r\nConnection: close\r\n\r\n");
        let response = self.exchange(host, service, false, get.as_bytes())?;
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
            ["ip", "-4", rest @ ..] | ["ip", rest @ ..] => self.ip(rest),
            ["ifconfig"] | ["ifconfig", "-a"] => self.ip(&[]),
            ["ifconfig", name] => self.ip(&["addr", "show", name]),
            ["ifconfig", "eth0", flag @ ("up" | "down")] => self.ip(&["link", "set", "eth0", flag]),
            ["ifconfig", "eth0", ip] => self.ip(&["addr", "replace", ip, "dev", "eth0"]),
            ["route"] | ["route", "-n"] | ["netstat", "-r" | "-rn" | "-nr"] => self.ip(&["route"]),
            ["arp"] | ["arp", "-a" | "-n"] => self.ip(&["neigh"]),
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
            ["ping", name, "-c", count] if *name != "-c" => {
                self.run(&["ping", "-c", count, name], input)
            }
            ["ping", name] | ["ping", "-c", _, name] if !name.starts_with('-') => {
                let count = if args.len() == 2 {
                    1
                } else {
                    args[2]
                        .parse()
                        .ok()
                        .filter(|n| (1..=8).contains(n))
                        .ok_or("ping count must be 1..8")?
                };
                let dst = self.resolve(name)?;
                self.path(dst)?.ping(dst, count)
            }
            ["nslookup" | "dig", name] => Ok(format!("{name} A {}\n", self.resolve(name)?)),
            ["dig", "+short", name] | ["dig", name, "+short"] => {
                Ok(format!("{}\n", self.resolve(name)?))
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
            ["nc", rest @ ..] => {
                let udp = rest.starts_with(&["-u"]);
                let rest = if udp { &rest[1..] } else { rest };
                let [host, number, payload @ ..] = rest else {
                    return Err("nc [-u] HOST PORT [TEXT]".into());
                };
                let joined = payload.join(" ");
                let bytes = if payload.is_empty() { input } else { &joined };
                Ok(text(&self.exchange(
                    host,
                    port(number)?,
                    udp,
                    bytes.as_bytes(),
                )?))
            }
            ["curl", url] | ["curl", "-i", url] => self.http(url, args.len() == 3),
            ["nettest"] => self.lo.self_test(),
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
