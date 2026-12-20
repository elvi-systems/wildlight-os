// Single peer IPv4 echo endpoint for private QEMU links.
#![forbid(unsafe_code)]
const IP: [u8; 4] = [10, 0, 2, 15];
const PORT: u16 = 8080;
const WINDOW: usize = 512;
fn get(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}
fn num(b: &[u8], i: usize) -> u32 {
    u32::from_be_bytes(b[i..i + 4].try_into().unwrap())
}
fn put(b: &mut [u8], i: usize, v: u16) {
    b[i..i + 2].copy_from_slice(&v.to_be_bytes())
}
fn set(b: &mut [u8], i: usize, v: u32) {
    b[i..i + 4].copy_from_slice(&v.to_be_bytes())
}
fn sum(b: &[u8], mut s: u32) -> u32 {
    let mut pairs = b.chunks_exact(2);
    for pair in &mut pairs {
        s += get(pair, 0) as u32
    }
    if let [n] = pairs.remainder() {
        s += (*n as u32) << 8
    }
    s
}
fn check(b: &[u8], s: u32) -> u16 {
    let mut v = sum(b, s);
    while v > 65535 {
        v = (v & 65535) + (v >> 16)
    }
    !(v as u16)
}
fn tcp_sum(ip: &[u8]) -> u16 {
    check(&ip[20..], sum(&ip[12..20], 6 + (ip.len() - 20) as u32))
}
#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Listen,
    Syn,
    Open,
    Last,
}
#[path = "datagram.rs"]
pub mod datagram;
pub struct Stack {
    pub udp: datagram::Udp,
    phase: Phase,
    peer: [u8; 4],
    port: u16,
    seq: u32,
    ack: u32,
    pending: [u8; 54 + WINDOW],
    len: usize,
    retries: u8,
    due: u64,
    pub bytes: u64,
    pub retries_sent: u64,
}
impl Stack {
    pub fn new() -> Self {
        Self {
            phase: Phase::Listen,
            udp: datagram::Udp::new(),
            peer: [0; 4],
            port: 0,
            seq: 0x547100,
            ack: 0,
            pending: [0; 54 + WINDOW],
            len: 0,
            retries: 0,
            due: 0,
            bytes: 0,
            retries_sent: 0,
        }
    }
    pub fn active(&self) -> bool {
        self.phase != Phase::Listen || self.udp.busy()
    }
    pub fn state(&self) -> &'static str {
        match self.phase {
            Phase::Listen => "listen",
            Phase::Syn => "syn",
            Phase::Open => "open",
            Phase::Last => "closing",
        }
    }
    fn reset(&mut self) {
        self.phase = Phase::Listen;
        self.len = 0
    }
    pub fn tick(&mut self, now: u64) -> Option<&[u8]> {
        self.udp.tick(now);
        if self.phase == Phase::Listen || now < self.due {
            return None;
        }
        if self.len == 0 || self.retries == 3 {
            self.reset();
            return None;
        }
        self.retries += 1;
        self.retries_sent = self.retries_sent.wrapping_add(1);
        self.due = now + (10 << self.retries);
        Some(&self.pending[..self.len])
    }
    pub fn packet(&mut self, mac: [u8; 6], b: &mut [u8], n: usize, now: u64) -> Option<usize> {
        if n < 42 || n > b.len() || b.len() < 600 || b[6] & 1 != 0 {
            return None;
        }
        if b[..6] != mac && b[..6] != [255; 6] {
            return None;
        }
        if get(b, 12) == 0x806 {
            if get(b, 20) == 2 {
                return self.udp.arp(b, mac);
            }
            if b[14..22] != [0, 1, 8, 0, 6, 4, 0, 1]
                || b[38..42] != self.udp.ip
                || b[22..28] != b[6..12]
            {
                return None;
            }
            b.copy_within(6..12, 0);
            b[6..12].copy_from_slice(&mac);
            put(b, 20, 2);
            b.copy_within(22..32, 32);
            b[22..28].copy_from_slice(&mac);
            b[28..32].copy_from_slice(&self.udp.ip);
            return Some(42);
        }
        if get(b, 12) != 0x800
            || b[14] != 0x45
            || get(b, 20) & 0xbfff != 0
            || b[22] == 0
            || check(&b[14..34], 0) != 0
        {
            return None;
        }
        let len = get(b, 16) as usize;
        if !(28..=1500).contains(&len)
            || len + 14 > n
            || b[26] == 0
            || b[26] >= 224
            || b[26..30] == self.udp.ip
        {
            return None;
        }
        let src: [u8; 4] = b[26..30].try_into().ok()?;
        let proto = b[23];
        if proto == 17 {
            return self.udp.input(&mut b[..len + 14], mac, src);
        }
        if b[..6] != mac
            || b[30..34] != self.udp.ip
            || matches!(self.udp.result, "discover" | "request")
        {
            return None;
        }
        if proto == 1 {
            if get(b, 34) != 0x800 || check(&b[34..14 + len], 0) != 0 {
                return None;
            }
            put(b, 34, 0);
            put(b, 36, 0);
            let c = check(&b[34..14 + len], 0);
            put(b, 36, c);
        } else if proto != 6
            || len < 40
            || get(b, 36) != PORT
            || get(b, 34) == 0
            || tcp_sum(&b[14..14 + len]) != 0
        {
            return None;
        }
        b.copy_within(6..12, 0);
        b[6..12].copy_from_slice(&mac);
        b[14..34].fill(0);
        b[14] = 0x45;
        b[22] = 64;
        b[23] = proto;
        b[26..30].copy_from_slice(&self.udp.ip);
        b[30..34].copy_from_slice(&src);
        let mut out = len;
        let mut track = false;
        if proto == 6 {
            let h = (b[46] >> 4) as usize * 4;
            if h < 20 || h > len - 20 {
                return None;
            }
            let port = get(b, 34);
            let seq = num(b, 38);
            let ack = num(b, 42);
            let flags = b[47];
            let mut bytes = len - 20 - h;
            let mut ctl = 16;
            let mut opts = 0;
            if self.phase == Phase::Listen {
                if flags & 0x3f != 2 || bytes != 0 {
                    return None;
                }
                self.peer = src;
                self.port = port;
                self.ack = seq.wrapping_add(1);
                self.seq = self.seq.wrapping_add(65537);
                self.phase = Phase::Syn;
                ctl = 18;
                opts = 4;
            } else {
                if src != self.peer || port != self.port {
                    return None;
                }
                if flags & 4 != 0 {
                    if seq == self.ack {
                        self.reset()
                    }
                    return None;
                }
                if self.phase == Phase::Syn && flags & 2 != 0 && seq.wrapping_add(1) == self.ack {
                    b[..self.len].copy_from_slice(&self.pending[..self.len]);
                    return Some(self.len);
                }
                if flags & 0x12 != 16 {
                    return None;
                }
                if self.len != 0 && ack != self.seq {
                    if seq != self.ack {
                        b[..self.len].copy_from_slice(&self.pending[..self.len]);
                        return Some(self.len);
                    }
                    return None;
                }
                if ack != self.seq {
                    return None;
                }
                if seq != self.ack {
                    bytes = 0
                } else {
                    self.len = 0;
                    if self.phase == Phase::Last {
                        self.reset();
                        return None;
                    }
                    self.phase = Phase::Open;
                    self.due = now + 200;
                    let original = bytes;
                    bytes = bytes.min(WINDOW).min(get(b, 48) as usize);
                    let fin = flags & 1 != 0 && bytes == original;
                    if original == 0 && !fin {
                        return None;
                    }
                    if bytes != 0 {
                        b.copy_within(34 + h..34 + h + bytes, 54);
                        self.bytes = self.bytes.wrapping_add(bytes as u64);
                        ctl |= 8;
                    }
                    if fin {
                        self.phase = Phase::Last;
                        ctl |= 1
                    }
                    self.ack = self.ack.wrapping_add(bytes as u32 + u32::from(fin));
                }
            }
            out = 40 + opts + bytes;
            b[34..54].fill(0);
            put(b, 34, PORT);
            put(b, 36, port);
            set(b, 38, self.seq);
            set(b, 42, self.ack);
            b[46] = if opts != 0 {
                b[54..58].copy_from_slice(&[2, 4, 2, 0]);
                0x60
            } else {
                0x50
            };
            b[47] = ctl;
            put(b, 48, WINDOW as u16);
            let c = tcp_sum(&b[14..14 + out]);
            put(b, 50, c);
            let consumed = bytes as u32 + u32::from(ctl & 3 != 0);
            if consumed != 0 {
                track = true;
                self.seq = self.seq.wrapping_add(consumed);
            }
        }
        put(b, 16, out as u16);
        let c = check(&b[14..34], 0);
        put(b, 24, c);
        if track {
            self.len = out + 14;
            self.retries = 0;
            self.due = now + 10;
            self.pending[..self.len].copy_from_slice(&b[..self.len]);
        }
        Some(out + 14)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MAC: [u8; 6] = [2, 0, 0, 0, 0, 1];
    const HOST: [u8; 6] = [2, 0, 0, 0, 0, 2];
    fn ip(proto: u8, len: u16) -> [u8; 1514] {
        let mut p = [0u8; 1514];
        p[..6].copy_from_slice(&MAC);
        p[6..12].copy_from_slice(&HOST);
        put(&mut p, 12, 0x800);
        p[14] = 0x45;
        put(&mut p, 16, len);
        p[22] = 64;
        p[23] = proto;
        p[26..30].copy_from_slice(&[10, 0, 2, 2]);
        p[30..34].copy_from_slice(&IP);
        let sum = check(&p[14..34], 0);
        put(&mut p, 24, sum);
        p
    }
    fn tcp(seq: u32, ack: u32, flags: u8, data: &[u8]) -> [u8; 1514] {
        let mut p = ip(6, 40 + data.len() as u16);
        put(&mut p, 34, 49152);
        put(&mut p, 36, 8080);
        set(&mut p, 38, seq);
        set(&mut p, 42, ack);
        p[46] = 80;
        p[47] = flags;
        put(&mut p, 48, 512);
        p[54..54 + data.len()].copy_from_slice(data);
        let sum = tcp_sum(&p[14..54 + data.len()]);
        put(&mut p, 50, sum);
        p
    }
    #[test]
    fn arp_reply() {
        let mut s = Stack::new();
        let mut p = [0u8; 1514];
        p[..6].fill(255);
        p[6..12].copy_from_slice(&HOST);
        p[12..22].copy_from_slice(&[8, 6, 0, 1, 8, 0, 6, 4, 0, 1]);
        p[22..28].copy_from_slice(&HOST);
        p[38..42].copy_from_slice(&IP);
        assert_eq!(s.packet(MAC, &mut p, 42, 0), Some(42));
        assert_eq!(&p[..6], &HOST);
        assert_eq!(&p[28..32], &IP);
        assert_eq!(get(&p, 20), 2);
    }
    #[test]
    fn odd_length_ping() {
        let mut p = ip(1, 29);
        p[34] = 8;
        p[42] = 0x53;
        let c = check(&p[34..43], 0);
        put(&mut p, 36, c);
        assert_eq!(Stack::new().packet(MAC, &mut p, 43, 0), Some(43));
        assert_eq!(p[34], 0);
        assert_eq!(p[42], 0x53);
        assert_eq!(check(&p[34..43], 0), 0);
        assert_eq!(check(&p[14..34], 0), 0)
    }
    #[test]
    fn truncated_and_corrupt_frames() {
        let mut s = Stack::new();
        for len in 0..54 {
            assert!(s.packet(MAC, &mut tcp(1, 0, 2, b""), len, 0).is_none())
        }
        for i in [14, 16, 23, 30, 36, 46, 50] {
            let mut p = tcp(1, 0, 2, b"");
            p[i] ^= 1;
            assert!(s.packet(MAC, &mut p, 54, 0).is_none());
        }
        let mut p = tcp(1, 0, 2, b"");
        put(&mut p, 20, 0x2000);
        put(&mut p, 24, 0);
        let c = check(&p[14..34], 0);
        put(&mut p, 24, c);
        assert!(s.packet(MAC, &mut p, 54, 0).is_none());
        assert!(!s.active())
    }
    #[test]
    fn loss_backoff_and_release() {
        let mut s = Stack::new();
        let mut syn = tcp(50, 0, 2, b"");
        assert_eq!(s.packet(MAC, &mut syn, 54, 0), Some(58));
        assert_eq!(tcp_sum(&syn[14..58]), 0);
        for t in [10, 30, 70] {
            assert!(s.tick(t - 1).is_none());
            assert_eq!(s.tick(t), Some(&syn[..58]));
        }
        assert!(s.tick(150).is_none());
        assert!(!s.active());
        assert_eq!(s.retries_sent, 3)
    }
    #[test]
    fn duplicate_segment_and_fin() {
        let mut s = Stack::new();
        s.packet(MAC, &mut tcp(u32::MAX, 0, 2, b""), 54, 0).unwrap();
        let ack = s.seq;
        let mut p = tcp(0, ack, 24, b"odd");
        let mut duplicate = p;
        assert_eq!(s.packet(MAC, &mut p, 57, 1), Some(57));
        assert_eq!(tcp_sum(&p[14..57]), 0);
        assert_eq!(s.packet(MAC, &mut duplicate, 57, 2), Some(57));
        assert_eq!(p, duplicate);
        assert_eq!(s.bytes, 3);
        let mut fin = tcp(3, s.seq, 17, b"");
        assert_eq!(s.packet(MAC, &mut fin, 54, 3), Some(54));
        assert_eq!(fin[47], 17);
        let mut last = tcp(4, s.seq, 16, b"");
        assert!(s.packet(MAC, &mut last, 54, 4).is_none());
        assert!(!s.active())
    }
}
