//! Fixed header. All integers little-endian. Validate route before allocating a payload.
use std::io::{self, ErrorKind::InvalidData, Read, Write};
pub const START: u8 = 1;
pub const CLICK: u8 = 2;
pub const FRAME: u8 = 3;
pub const FAILURE: u8 = 4;
pub const TICK: u8 = 5;
pub const UNCHANGED: u8 = 6;
pub const NETWORK: u8 = 7;
pub const NO_TIMER: u32 = u32::MAX;
const MAX_START_BYTES:usize=32*1024*1024;
const MAGIC: &[u8; 4] = b"MWJ2";
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub session: u64,
    pub navigation: u64,
    pub tab: u64,
    pub seq: u32,
}
pub struct Packet {
    pub route: Route,
    pub kind: u8,
    pub body: Vec<u8>,
}
fn valid(kind: u8, n: usize) -> bool {
    match kind {
        START => n <= MAX_START_BYTES,
        CLICK => n == 4,
        FRAME => (5..=super::MAX_DOM_SNAPSHOT + 4).contains(&n),
        TICK => n == 0,
        UNCHANGED => n == 4,
        FAILURE => (1..=4096).contains(&n),
        NETWORK => (1..=8 * 1024 * 1024).contains(&n),
        _ => false,
    }
}
pub fn send(mut w: impl Write, r: Route, kind: u8, data: &[u8]) -> io::Result<()> {
    if !valid(kind, data.len()) {
        return Err(InvalidData.into());
    }
    w.write_all(MAGIC)?;
    w.write_all(&[kind])?;
    w.write_all(&r.session.to_le_bytes())?;
    w.write_all(&r.navigation.to_le_bytes())?;
    w.write_all(&r.tab.to_le_bytes())?;
    w.write_all(&r.seq.to_le_bytes())?;
    w.write_all(&(data.len() as u32).to_le_bytes())?;
    w.write_all(data)?;
    w.flush()
}
pub fn read(mut r: impl Read, expected: Option<Route>, allowed: &[u8]) -> io::Result<Packet> {
    let mut h = [0; 37];
    r.read_exact(&mut h)?;
    let route = Route {
        session: u64::from_le_bytes(h[5..13].try_into().unwrap()),
        navigation: u64::from_le_bytes(h[13..21].try_into().unwrap()),
        tab: u64::from_le_bytes(h[21..29].try_into().unwrap()),
        seq: u32::from_le_bytes(h[29..33].try_into().unwrap()),
    };
    let kind = h[4];
    let size = u32::from_le_bytes(h[33..37].try_into().unwrap()) as usize;
    if &h[..4] != MAGIC
        || !allowed.contains(&kind)
        || !valid(kind, size)
        || route.tab == 0
        || route.session == 0
        || route.navigation == 0
        || expected.map_or(route.seq != 0, |v| v != route)
    {
        return Err(InvalidData.into());
    }
    let mut body = vec![0; size];
    r.read_exact(&mut body)?;
    Ok(Packet { route, kind, body })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timer_packets_have_bounded_shape() {
        let route = Route {
            session: 1,
            tab: 1,
            navigation: 1,
            seq: 1,
        };
        for (kind, body) in [(TICK, &[][..]), (UNCHANGED, &[16, 0, 0, 0][..])] {
            let mut buf = vec![];
            send(&mut buf, route, kind, body).unwrap();
            assert_eq!(read(&buf[..], Some(route), &[kind]).unwrap().body, body);
        }
        assert!(send(Vec::new(), route, TICK, &[0]).is_err());
        assert!(send(Vec::new(), route, UNCHANGED, &[0; 5]).is_err());
        assert!(send(Vec::new(), route, FRAME, &[0; 4]).is_err());
        assert!(send(Vec::new(), route, START, &vec![0; MAX_START_BYTES]).is_ok());
        assert!(send(Vec::new(), route, START, &vec![0; MAX_START_BYTES + 1]).is_err());
        assert!(send(Vec::new(), route, NETWORK, b"[]").is_ok());
        assert!(send(Vec::new(), route, NETWORK, &[0; 8 * 1024 * 1024]).is_ok());
        assert!(send(Vec::new(), route, NETWORK, &[0; 8 * 1024 * 1024 + 1]).is_err());
    }
    #[test]
    fn rejects_bad_version_route_type_size_and_truncation() {
        let route = Route {
            session: 1,
            tab: 2,
            navigation: 7,
            seq: 2,
        };
        let mut buf = vec![];
        send(&mut buf, route, FRAME, b"1234{}").unwrap();
        for pos in [3, 4, 5, 13, 21, 29, 36] {
            let mut wrong = buf.clone();
            wrong[pos] ^= 0x40;
            assert_eq!(
                read(&wrong[..], Some(route), &[FRAME])
                    .err()
                    .unwrap()
                    .kind(),
                InvalidData
            );
        }
        for n in 0..buf.len() {
            assert!(read(&buf[..n], Some(route), &[FRAME]).is_err())
        }
        assert_eq!(
            read(&buf[..], Some(route), &[FRAME]).unwrap().body,
            b"1234{}"
        )
    }
}
