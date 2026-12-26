use super::{
    io,
    libc::*,
    request::{Reply, Request, denied},
};
use rustix::net::{AddressFamily, SocketFlags, SocketType, socket_with};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::fd::OwnedFd;

fn destination(req: &Request, address: u64, len: u64) -> io::Result<SocketAddr> {
    let size = match len {
        16 | 28 => len as usize,
        _ => return Err(denied()),
    };
    let mut bytes = [0; 28];
    if req.copy(address, &mut bytes[..size])? != size {
        return Err(denied());
    }
    let port = u16::from_be_bytes([bytes[2], bytes[3]]);
    let ip = match (u16::from_ne_bytes([bytes[0], bytes[1]]) as i32, len) {
        (AF_INET, 16) => IpAddr::V4(Ipv4Addr::new(bytes[4], bytes[5], bytes[6], bytes[7])),
        (AF_INET6, 28) => {
            let mut data = [0; 16];
            data.copy_from_slice(&bytes[8..24]);
            IpAddr::V6(Ipv6Addr::from(data))
        }
        _ => return Err(denied()),
    };
    let check = ip.to_canonical();
    if check.is_unspecified()
        || check.is_loopback()
        || check.is_multicast()
        || check == IpAddr::V4(Ipv4Addr::BROADCAST)
    {
        return Err(denied());
    }
    for addr in nix::ifaddrs::getifaddrs()?.filter_map(|entry| entry.address) {
        let local = addr
            .as_sockaddr_in()
            .map(|a| IpAddr::V4(a.ip()))
            .or_else(|| addr.as_sockaddr_in6().map(|a| IpAddr::V6(a.ip())));
        if local.is_some_and(|ip| ip.to_canonical() == check) {
            return Err(denied());
        }
    }
    Ok(SocketAddr::new(ip, port))
}

pub(super) fn connect(
    req: &Request,
    [a, b, c, ..]: [u64; 6],
    pending: usize,
) -> io::Result<Option<OwnedFd>> {
    let addr = destination(req, b, c)?;
    let socket = req.socket(a as i32)?;
    super::connections::start(socket, addr, pending)
}

pub(super) fn socket([a, b, c, ..]: [u64; 6]) -> Reply {
    let family = match a as i32 {
        AF_INET => AddressFamily::INET,
        AF_INET6 => AddressFamily::INET6,
        _ => return Err(denied()),
    };
    let ty = match b as i32 & !(SOCK_CLOEXEC | SOCK_NONBLOCK) {
        SOCK_STREAM if c == 0 || c == IPPROTO_TCP as u64 => SocketType::STREAM,
        SOCK_DGRAM if c == 0 || c == IPPROTO_UDP as u64 => SocketType::DGRAM,
        _ => return Err(denied()),
    };
    let mut flags = SocketFlags::CLOEXEC;
    if b as i32 & SOCK_NONBLOCK != 0 {
        flags |= SocketFlags::NONBLOCK;
    }
    let socket = socket_with(family, ty, flags, None)?;
    Ok(Some((socket, b as i32 & SOCK_CLOEXEC != 0)))
}
