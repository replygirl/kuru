//! Receive one image selection. No text fallback, command execution or
//! file URLs. Both pipes and incremental X properties have a finite budget.
use super::{Error, Image, Limits, check};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use std::cell::Cell;
use std::io::Read;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};
use wl_clipboard_rs::paste::{self, ClipboardType::Regular, MimeType, Seat::Unspecified};
use x11rb::{
    CURRENT_TIME, NONE,
    connection::Connection,
    protocol::{Event, xproto::*},
    rust_connection::RustConnection,
};

const TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/gif"];
// Neither protocol says that the selection's owner has stopped. An owner that
// sends nothing for this long has. A slow transfer can take any time: its size
// is limited and the person can cancel it.
const STALL: Duration = Duration::from_secs(5);
// Notice a cancellation promptly even if the owner stops writing.
const POLL_SLICE: Duration = Duration::from_millis(50);

struct Wait<'a> {
    cancelled: &'a dyn Fn() -> bool,
    now: &'a dyn Fn() -> Instant,
    last: Cell<Instant>,
}

impl<'a> Wait<'a> {
    fn new(cancelled: &'a dyn Fn() -> bool, now: &'a dyn Fn() -> Instant) -> Self {
        Self {
            cancelled,
            now,
            last: Cell::new(now()),
        }
    }

    fn left(&self) -> Result<Duration, Error> {
        let quiet = (self.now)().saturating_duration_since(self.last.get());
        if (self.cancelled)() || quiet >= STALL {
            return Err(Error::Unavailable);
        }
        Ok(STALL - quiet)
    }

    /// The owner or the display server answered. Start the wait again.
    fn arrived(&self) -> Result<(), Error> {
        self.last.set((self.now)());
        self.left().map(drop)
    }
}

fn unavailable<T>(_: T) -> Error {
    Error::Unavailable
}

pub(super) fn read(limits: Limits, cancelled: &dyn Fn() -> bool) -> Result<Image, Error> {
    let wait = Wait::new(cancelled, &Instant::now);
    // The Wayland client's inherited-socket mode claims an arbitrary fd
    // and removes the variable process-wide. Only open a fresh connection.
    if std::env::var_os("WAYLAND_SOCKET").is_some() {
        return Err(Error::Unavailable);
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match paste::get_mime_types(Regular, Unspecified) {
            Ok(kinds) => {
                wait.arrived()?;
                let kind = TYPES
                    .into_iter()
                    .find(|name| kinds.contains(*name))
                    .ok_or(Error::Unavailable)?;
                let (pipe, _) = paste::get_contents(Regular, Unspecified, MimeType::Specific(kind))
                    .map_err(unavailable)?;
                return receive(pipe, limits.encoded, &wait);
            }
            // Desktops without the data-control protocol can still
            // advertise the current selection via their X11 bridge.
            Err(paste::Error::MissingProtocol { .. }) => {}
            Err(_) => return Err(Error::Unavailable),
        }
    }
    x11("CLIPBOARD", limits.encoded, &wait)
}

fn ready(fd: &impl AsFd, wait: &Wait<'_>) -> Result<(), Error> {
    loop {
        let slice = wait.left()?.min(POLL_SLICE).max(Duration::from_millis(1));
        let timeout = PollTimeout::try_from(slice).map_err(unavailable)?;
        let mut fds = [PollFd::new(fd.as_fd(), PollFlags::POLLIN)];
        if poll(&mut fds, timeout).map_err(unavailable)? != 0 {
            wait.left()?;
            return Ok(());
        }
    }
}

fn receive(mut pipe: impl Read + AsFd, limit: usize, wait: &Wait<'_>) -> Result<Image, Error> {
    let mut bytes = Vec::new();
    let mut buf = [0u8; 16384];
    loop {
        ready(&pipe, wait)?;
        let n = pipe.read(&mut buf).map_err(unavailable)?;
        if n == 0 {
            return if bytes.is_empty() {
                Err(Error::Unavailable)
            } else {
                Ok(Image::Encoded(bytes))
            };
        }
        check(n, limit - bytes.len())?;
        bytes.extend_from_slice(&buf[..n]);
        wait.arrived()?;
    }
}

fn next<T>(
    c: &RustConnection,
    wait: &Wait<'_>,
    mut accept: impl FnMut(Event) -> Option<T>,
) -> Result<T, Error> {
    loop {
        wait.left()?;
        if let Some(event) = c.poll_for_event().map_err(unavailable)? {
            if let Some(value) = accept(event) {
                wait.arrived()?;
                return Ok(value);
            }
        } else {
            ready(c.stream(), wait)?;
        }
    }
}

fn atom(c: &RustConnection, name: &str) -> Result<Atom, Error> {
    c.intern_atom(false, name.as_bytes())
        .map_err(unavailable)?
        .reply()
        .map_err(unavailable)
        .map(|r| r.atom)
}

fn window() -> Result<(RustConnection, Window), Error> {
    let (c, screen) = RustConnection::connect(None).map_err(unavailable)?;
    let window = c.generate_id().map_err(unavailable)?;
    let parent = c.setup().roots.get(screen).ok_or(Error::Unavailable)?.root;
    c.create_window(
        0,
        window,
        parent,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )
    .map_err(unavailable)?
    .check()
    .map_err(unavailable)?;
    Ok((c, window))
}

fn x11(selection: &str, limit: usize, wait: &Wait<'_>) -> Result<Image, Error> {
    wait.left()?;
    let (c, window) = window()?;
    let selection = atom(&c, selection)?;
    let incr = atom(&c, "INCR")?;
    for mime in TYPES {
        wait.left()?;
        let target = atom(&c, mime)?;
        c.convert_selection(window, selection, target, target, CURRENT_TIME)
            .map_err(unavailable)?;
        c.flush().map_err(unavailable)?;
        let property = next(&c, wait, |event| match event {
            Event::SelectionNotify(e)
                if e.requestor == window && e.selection == selection && e.target == target =>
            {
                Some(e.property)
            }
            _ => None,
        })?;
        if property == NONE {
            continue;
        }
        if property != target {
            return Err(Error::Unavailable);
        }
        // ICCCM incremental transfers advance only after the requestor
        // deletes the property. A partial read never authorizes another.
        let get = |left: usize| -> Result<GetPropertyReply, Error> {
            let words = u32::try_from(left.div_ceil(4).max(1)).map_err(|_| Error::TooLarge)?;
            let r = c
                .get_property(true, window, target, AtomEnum::ANY, 0, words)
                .map_err(unavailable)?
                .reply()
                .map_err(unavailable)?;
            wait.arrived()?;
            if r.bytes_after != 0 {
                return Err(Error::TooLarge);
            }
            Ok(r)
        };
        let part = get(limit)?;
        if part.type_ == target && part.format == 8 {
            check(part.value.len(), limit)?;
            return Ok(Image::Encoded(part.value));
        }
        if part.type_ != incr {
            return Err(Error::Unavailable);
        }
        let announced = part
            .value32()
            .and_then(|mut words| words.next())
            .ok_or(Error::Unavailable)?;
        check(announced as usize, limit)?;
        let mut bytes = Vec::new();
        loop {
            next(&c, wait, |event| match event {
                Event::PropertyNotify(e)
                    if e.window == window && e.atom == target && e.state == Property::NEW_VALUE =>
                {
                    Some(())
                }
                _ => None,
            })?;
            let part = get(limit - bytes.len())?;
            if part.type_ != target || part.format != 8 {
                return Err(Error::Unavailable);
            }
            if part.value.is_empty() {
                return Ok(Image::Encoded(bytes));
            }
            check(part.value.len(), limit - bytes.len())?;
            bytes.extend(part.value);
        }
    }
    Err(Error::Unavailable)
}

#[cfg(feature = "test-support")]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the private clipboard fixture asserts X11 handshakes and Wayland pipe setup"
)]
mod fixture;
#[cfg(feature = "test-support")]
pub use fixture::check_private_image;
