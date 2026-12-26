//! Hold a blocking caller's notification until its connect finishes.
//! The single broker must still service unrelated syscalls in the group.

use nix::poll::{PollFd, PollFlags, poll};
use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    io::Errno,
    net::{connect, getpeername, sockopt},
};
use std::{
    io,
    net::SocketAddr,
    os::fd::{AsFd, OwnedFd},
};

const LIMIT: usize = 32;

pub(super) fn start(
    socket: OwnedFd,
    addr: SocketAddr,
    pending: usize,
) -> io::Result<Option<OwnedFd>> {
    // pidfd_getfd shares the open file description. Never alter a pipe or
    // file, and preserve the immediate result for a nonblocking caller.
    sockopt::socket_type(&socket)?;
    let flags = fcntl_getfl(&socket)?;
    if flags.contains(OFlags::NONBLOCK) {
        connect(&socket, &addr)?;
        return Ok(None);
    }
    if pending >= LIMIT {
        return Err(Errno::AGAIN.into());
    }
    // The child filter refuses F_SETFL. Restore the original flags before
    // returning to the listener, even when the connection fails.
    fcntl_setfl(&socket, flags | OFlags::NONBLOCK)?;
    let result = connect(&socket, &addr);
    fcntl_setfl(&socket, flags)?;
    match result {
        Err(Errno::INPROGRESS) => Ok(Some(socket)),
        Ok(()) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn complete(socket: &OwnedFd) -> io::Result<()> {
    sockopt::socket_error(socket)??;
    // A forked sibling could already have consumed the pending socket error.
    getpeername(socket)?.ok_or(Errno::NOTCONN)?;
    Ok(())
}

pub(super) fn readiness<T>(
    listener: &impl AsFd,
    pending: &[(OwnedFd, T)],
) -> io::Result<(PollFlags, [bool; LIMIT])> {
    let mut fds: [PollFd; LIMIT + 1] =
        std::array::from_fn(|_| PollFd::new(listener.as_fd(), PollFlags::POLLIN));
    let fds = fds.get_mut(..=pending.len()).ok_or(Errno::INVAL)?;
    for (slot, (socket, _)) in fds[1..].iter_mut().zip(pending) {
        *slot = PollFd::new(socket.as_fd(), PollFlags::POLLOUT);
    }
    let mut ready = [false; LIMIT];
    match poll(fds, 50_u16) {
        Ok(0) | Err(nix::errno::Errno::EINTR) => return Ok((PollFlags::empty(), ready)),
        Err(error) => return Err(error.into()),
        Ok(_) => {}
    }
    for (slot, fd) in ready.iter_mut().zip(&fds[1..]) {
        *slot = fd.any().ok_or(Errno::IO)?;
    }
    Ok((fds[0].revents().ok_or(Errno::IO)?, ready))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::net::{AddressFamily, SocketType, socket};
    use std::{
        io::{Read, Write},
        net::TcpListener,
        os::unix::net::UnixStream,
        time::{Duration, Instant},
    };

    #[test]
    fn a_waiting_socket_does_not_block_the_listener_or_ready_sockets() -> io::Result<()> {
        let (listener, mut client) = UnixStream::pair()?;
        let (mut full, mut drain) = UnixStream::pair()?;
        full.set_nonblocking(true)?;
        let mut written = 0;
        loop {
            match full.write(&[1; 8192]) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(size) => written += size,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
            assert!(written <= 16 * 1024 * 1024);
        }
        let (other, _peer) = UnixStream::pair()?;
        let pending = [(full.into(), ()), (other.into(), ())];
        client.write_all(b"!")?;
        assert!(
            readiness::<()>(&listener, &[])?
                .0
                .contains(PollFlags::POLLIN)
        );
        let (signals, ready) = readiness(&listener, &pending)?;
        assert!(signals.contains(PollFlags::POLLIN));
        assert_eq!(&ready[..2], &[false, true]);
        drain.set_nonblocking(true)?;
        drain.read_exact(&mut vec![0; written])?;
        assert!(readiness(&listener, &pending)?.1[0]);
        Ok(())
    }

    #[test]
    fn blocking_connect_waits_for_the_socket_result_and_restores_flags() -> io::Result<()> {
        // This checks the descriptor mechanism below the destination gate.
        // The native restricted launch separately refuses loopback access.
        let server = TcpListener::bind("127.0.0.1:0")?;
        let addr = server.local_addr()?;
        let create = || socket(AddressFamily::INET, SocketType::STREAM, None);
        let tcp = create()?;
        let shared = tcp.try_clone()?;
        let flags = fcntl_getfl(&shared)?;
        assert!(complete(&shared).is_err());
        if let Some(connecting) = start(tcp, addr, 0)? {
            let (listener, _client) = UnixStream::pair()?;
            let pending = [(connecting, ())];
            let started = Instant::now();
            while !readiness(&listener, &pending)?.1[0] {
                assert!(started.elapsed() < Duration::from_secs(5));
            }
            complete(&pending[0].0)?;
        }
        assert_eq!(fcntl_getfl(&shared)?, flags);
        assert!(getpeername(&shared)?.is_some());
        assert_eq!(
            start(create()?, addr, LIMIT).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );

        let nonblocking = create()?;
        fcntl_setfl(&nonblocking, flags | OFlags::NONBLOCK)?;
        match start(nonblocking, addr, LIMIT) {
            Ok(None) => {}
            Err(e) if e.raw_os_error() == Some(Errno::INPROGRESS.raw_os_error()) => {}
            unexpected => panic!("nonblocking caller was not answered immediately: {unexpected:?}"),
        }
        Ok(())
    }
}
