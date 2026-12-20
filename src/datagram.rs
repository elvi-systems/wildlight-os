// A private /24 link. One RX mailbox, one pending ARP or control exchange.
use super::{check, get, num, put, set, sum, IP};
use core::net::Ipv4Addr;
type Addr = [u8; 4];
const DNS_PORT: u16 = 53123;
#[derive(PartialEq, Clone, Copy)]
enum State {
    Idle,
    Discover,
    Request,
    Resolve,
    Query,
    Send,
}
pub struct Udp {
    pub ip: Addr,
    server: Addr,
    pub dns: Addr,
    offer: Addr,
    next: Addr,
    pub result: &'static str,
    pub answer: Addr,
    pub lease: u32,
    phase: State,
    id: u32,
    until: u64,
    port: u16,
    tx: [u8; 256],
    len: usize,
    dst: u16,
    rx: [u8; 256],
    pub from: Addr,
    pub source: u16,
    size: usize,
}
fn host(a: Addr) -> bool {
    a[0] != 0 && a[0] < 224 && !matches!(a[3], 0 | 255)
}
fn finish(b: &mut [u8], mac: [u8; 6], ip: Addr, to: Addr, src: u16, dst: u16, n: usize) -> usize {
    b[6..12].copy_from_slice(&mac);
    put(b, 12, 0x800);
    b[14..42].fill(0);
    b[14] = 0x45;
    b[22] = 64;
    b[23] = 17;
    put(b, 16, (n + 28) as u16);
    b[26..30].copy_from_slice(&ip);
    b[30..34].copy_from_slice(&to);
    let c = check(&b[14..34], 0);
    put(b, 24, c);
    put(b, 34, src);
    put(b, 36, dst);
    put(b, 38, (n + 8) as u16);
    let c = check(&b[34..42 + n], sum(&b[26..34], 25 + n as u32));
    put(b, 40, if c == 0 { 65535 } else { c });
    42 + n
}
impl Udp {
    pub fn new() -> Self {
        Self {
            ip: IP,
            server: [0; 4],
            dns: [10, 0, 2, 3],
            offer: [0; 4],
            next: [0; 4],
            result: "idle",
            answer: [0; 4],
            lease: 0,
            phase: State::Idle,
            id: 0x574c0000,
            until: 0,
            port: 0,
            tx: [0; 256],
            len: 0,
            dst: 0,
            rx: [0; 256],
            from: [0; 4],
            source: 0,
            size: 0,
        }
    }
    pub fn busy(&self) -> bool {
        self.phase != State::Idle
    }
    fn done(&mut self, s: &'static str) {
        self.result = s;
        self.phase = State::Idle
    }
    pub fn tick(&mut self, now: u64) {
        if self.busy() && now >= self.until {
            self.done("timeout")
        }
    }
    pub fn bind(&mut self, p: u16) -> bool {
        if self.port != 0 || p < 1024 || p == DNS_PORT || self.busy() {
            return false;
        }
        self.port = p;
        true
    }
    pub fn close(&mut self) {
        if self.phase == State::Send {
            self.done("cancelled")
        }
        self.port = 0;
        self.source = 0
    }
    pub fn recv(&mut self) -> Option<&[u8]> {
        if self.source == 0 {
            return None;
        }
        self.source = 0;
        Some(&self.rx[..self.size])
    }
    pub fn start(&mut self, cmd: &str, b: &mut [u8], mac: [u8; 6], now: u64) -> Option<usize> {
        if self.busy() || b.len() < 342 {
            return None;
        }
        self.id = self.id.wrapping_add(1);
        self.until = now + 80;
        if cmd == "dhcp" {
            if self.port != 0 {
                return None;
            }
            self.phase = State::Discover;
            self.result = "discover";
            return Some(self.dhcp(b, mac));
        }
        if let Some(name) = cmd.strip_prefix("dns ") {
            if !host(self.dns) || name.len() > 220 {
                return None;
            }
            self.tx[..12].fill(0);
            put(&mut self.tx, 0, self.id as u16);
            self.tx[2] = 1;
            self.tx[5] = 1;
            let mut n = 12;
            for label in name.split('.') {
                if !(1..=63).contains(&label.len())
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                {
                    return None;
                }
                self.tx[n] = label.len() as u8;
                n += 1;
                self.tx[n..n + label.len()].copy_from_slice(label.as_bytes());
                n += label.len()
            }
            self.tx[n..n + 5].copy_from_slice(&[0, 0, 1, 0, 1]);
            self.len = n + 5;
            self.dst = 53;
            self.next = self.dns;
            self.phase = State::Resolve;
        } else {
            let mut parts = cmd.strip_prefix("socket send ")?.splitn(3, ' ');
            let to = parts.next()?.parse::<Ipv4Addr>().ok()?.octets();
            let port = parts.next()?.parse::<u16>().ok()?;
            let data = parts.next()?.as_bytes();
            if self.port == 0
                || port == 0
                || data.is_empty()
                || data.len() > 256
                || !host(to)
                || to[..3] != self.ip[..3]
                || to == self.ip
            {
                return None;
            }
            self.next = to;
            self.dst = port;
            self.len = data.len();
            self.tx[..self.len].copy_from_slice(data);
            self.phase = State::Send
        }
        self.result = "arp";
        b[..42].fill(0);
        b[..6].fill(255);
        b[6..12].copy_from_slice(&mac);
        b[12..22].copy_from_slice(&[8, 6, 0, 1, 8, 0, 6, 4, 0, 1]);
        b[22..28].copy_from_slice(&mac);
        b[28..32].copy_from_slice(&self.ip);
        b[38..42].copy_from_slice(&self.next);
        Some(42)
    }
    pub fn arp(&mut self, b: &mut [u8], mac: [u8; 6]) -> Option<usize> {
        if !matches!(self.phase, State::Send | State::Resolve)
            || b[14..22] != [0, 1, 8, 0, 6, 4, 0, 2]
            || b[22..28] != b[6..12]
            || b[28..32] != self.next
            || b[32..38] != mac
            || b[38..42] != self.ip
        {
            return None;
        }
        b.copy_within(6..12, 0);
        b[42..42 + self.len].copy_from_slice(&self.tx[..self.len]);
        let port = if self.phase == State::Send {
            self.done("sent");
            self.port
        } else {
            self.phase = State::Query;
            self.result = "query";
            DNS_PORT
        };
        Some(finish(b, mac, self.ip, self.next, port, self.dst, self.len))
    }
    fn dhcp(&self, b: &mut [u8], mac: [u8; 6]) -> usize {
        b[..6].fill(255);
        let p = &mut b[42..342];
        p.fill(0);
        p[..3].copy_from_slice(&[1, 1, 6]);
        set(p, 4, self.id);
        p[10] = 128;
        p[28..34].copy_from_slice(&mac);
        set(p, 236, 0x63825363);
        p[240..250].copy_from_slice(&[53, 1, 1, 55, 4, 1, 3, 6, 51, 255]);
        if self.phase == State::Request {
            p[242] = 3;
            p[249..251].copy_from_slice(&[50, 4]);
            p[251..255].copy_from_slice(&self.offer);
            p[255..257].copy_from_slice(&[54, 4]);
            p[257..261].copy_from_slice(&self.server);
            p[261] = 255
        }
        finish(b, mac, [0; 4], [255; 4], 68, 67, 300)
    }
    pub fn input(&mut self, b: &mut [u8], mac: [u8; 6], src: Addr) -> Option<usize> {
        let port = get(b, 34);
        let dest = get(b, 36);
        if port == 0
            || get(b, 38) as usize != b.len() - 34
            || get(b, 40) != 0 && check(&b[34..], sum(&b[26..34], 17 + get(b, 38) as u32)) != 0
        {
            return None;
        }
        let p = &b[42..];
        if port == 67 && dest == 68 && matches!(self.phase, State::Discover | State::Request) {
            if p.len() < 241
                || p[..3] != [2, 1, 6]
                || num(p, 4) != self.id
                || p[28..34] != mac
                || num(p, 236) != 0x63825363
            {
                return None;
            }
            let addr: Addr = p[16..20].try_into().ok()?;
            if b[30..34] != [255; 4] && b[30..34] != addr {
                return None;
            }
            let (mut kind, mut server, mut dns, mut lease) = (0, [0; 4], [0; 4], 0);
            let mut opts = &p[240..];
            loop {
                let (&key, rest) = opts.split_first()?;
                opts = rest;
                if key == 255 {
                    break;
                }
                if key == 0 {
                    continue;
                }
                let (&n, rest) = opts.split_first()?;
                let val = rest.get(..n as usize)?;
                opts = &rest[n as usize..];
                match (key, n) {
                    (53, 1) => kind = val[0],
                    (54, 4) => server.copy_from_slice(val),
                    (6, 4..) => dns.copy_from_slice(&val[..4]),
                    (51, 4) => lease = num(val, 0),
                    (1, 4) if val != [255, 255, 255, 0] => return None,
                    _ => {}
                }
            }
            if !host(server) || server != src {
                return None;
            }
            if self.phase == State::Discover && kind == 2 && host(addr) && addr[..3] == server[..3]
            {
                self.phase = State::Request;
                self.server = server;
                self.offer = addr;
                self.result = "request";
                return Some(self.dhcp(b, mac));
            }
            if self.phase == State::Request && server == self.server {
                if kind == 6 {
                    self.done("nak")
                } else if kind == 5 && addr == self.offer && lease > 0 {
                    self.ip = addr;
                    self.lease = lease;
                    self.dns = if host(dns) && dns[..3] == addr[..3] {
                        dns
                    } else {
                        [0; 4]
                    };
                    self.done("bound")
                }
            }
        } else if b[30..34] == self.ip && b[..6] == mac {
            if self.phase == State::Query && port == 53 && src == self.dns && dest == DNS_PORT {
                let n = self.len;
                if p.len() >= n
                    && get(p, 0) == self.id as u16
                    && get(p, 2) & 0xfa00 == 0x8000
                    && get(p, 4) == 1
                    && p[12..n].eq_ignore_ascii_case(&self.tx[12..n])
                {
                    if p[3] & 15 != 0 || get(p, 6) == 0 {
                        self.done("no-answer")
                    } else if p.len() >= n + 16
                        && p[n..n + 6] == [192, 12, 0, 1, 0, 1]
                        && get(p, n + 10) == 4
                    {
                        self.answer.copy_from_slice(&p[n + 12..n + 16]);
                        self.done("resolved")
                    }
                }
            } else if dest != 0 && dest == self.port && self.source == 0 && p.len() <= self.rx.len()
            {
                self.source = port;
                self.from = src;
                self.size = p.len();
                self.rx[..p.len()].copy_from_slice(p)
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        let mut u = Udp::new();
        let mut b = [0; 600];
        let mac = [2; 6];
        assert!(!u.bind(68) && !u.bind(DNS_PORT) && u.bind(9000) && !u.bind(9010));
        for s in [
            "dhcp",
            "socket send 10.0.3.1 123 x",
            "dns bad..name",
            "dns .",
            "dns -bad",
        ] {
            assert!(u.start(s, &mut b, mac, 0).is_none())
        }
        assert_eq!(u.start("dns edge.test", &mut b, mac, 0), Some(42));
        u.tick(80);
        assert!(!u.busy());
        u.close();
        assert_eq!(u.start("dhcp", &mut b, mac, 81), Some(342));
        assert_eq!(check(&b[14..34], 0), 0);
        assert_eq!(check(&b[34..342], sum(&b[26..34], 325)), 0)
    }
    #[test]
    fn mailbox() {
        let mut u = Udp::new();
        let mut b = [0; 600];
        let mac = [2; 6];
        let peer = [10, 0, 2, 2];
        u.bind(9000);
        b[..6].copy_from_slice(&mac);
        b[42] = 42;
        let n = finish(&mut b, mac, peer, IP, 3000, 9000, 1);
        b[42] ^= 1;
        u.input(&mut b[..n], mac, peer);
        assert!(u.recv().is_none());
        b[42] ^= 1;
        u.input(&mut b[..n], mac, peer);
        assert_eq!(u.recv(), Some(&[42][..]));
        assert!(u.recv().is_none())
    }
}
