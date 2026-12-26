//! Exercise the same transfers under a dedicated X server. Even on a
//! misconfigured test display only a private selection atom is used.
use super::*;
use std::{
    io::Write,
    os::unix::net::UnixStream,
    sync::atomic::{AtomicU64, Ordering},
};
use x11rb::wrapper::ConnectionExt as _;

/// Nearly the whole wait, so that two such pauses exceed it.
const PAUSE: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Steady,
    /// Pauses before every chunk, for longer than one wait in total.
    Slow,
    /// Stops after its first chunk.
    Stops,
}

/// Time on the reader's clock passes only when the owner says so. Let the
/// reader stop if the owner fails, because the test joins it.
struct Release<'a>(&'a AtomicU64);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(3600, Ordering::AcqRel);
    }
}

pub fn check_private_image(png: &[u8]) {
    let name = format!("KURU_TEST_{}", std::process::id());
    let (owner, window) = window().unwrap();
    let selection = atom(&owner, &name).unwrap();
    let target = atom(&owner, "image/png").unwrap();
    owner
        .set_selection_owner(window, selection, CURRENT_TIME)
        .unwrap()
        .check()
        .unwrap();
    for (incremental, limit, pace) in [
        (false, 1, Owner::Steady),
        (false, png.len(), Owner::Steady),
        (true, png.len(), Owner::Steady),
        (true, png.len(), Owner::Slow),
        (true, png.len(), Owner::Stops),
    ] {
        let start = Instant::now();
        let passed = AtomicU64::new(0);
        let clock = || start + Duration::from_secs(passed.load(Ordering::Acquire));
        let owner_wait = Wait::new(&|| false, &Instant::now);
        let received = std::thread::scope(|scope| {
            let reader = scope.spawn(|| x11(&name, limit, &Wait::new(&|| false, &clock)));
            let release = Release(&passed);
            let request = next(&owner, &owner_wait, |event| match event {
                Event::SelectionRequest(r) if r.owner == window && r.selection == selection => {
                    Some(r)
                }
                _ => None,
            })
            .expect("private X image request");
            let dest = request.requestor;
            assert_eq!(request.target, target);
            assert_eq!(request.property, target);
            let publish = |bytes: &[u8]| {
                owner
                    .change_property8(PropMode::REPLACE, dest, target, target, bytes)
                    .unwrap();
                owner.flush().unwrap();
            };
            if incremental {
                owner
                    .change_window_attributes(
                        dest,
                        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
                    )
                    .unwrap();
                owner
                    .change_property32(
                        PropMode::REPLACE,
                        dest,
                        target,
                        atom(&owner, "INCR").unwrap(),
                        &[png.len() as u32],
                    )
                    .unwrap();
            } else {
                publish(png);
            }
            owner
                .send_event(
                    false,
                    dest,
                    EventMask::NO_EVENT,
                    SelectionNotifyEvent {
                        response_type: SELECTION_NOTIFY_EVENT,
                        sequence: 0,
                        time: request.time,
                        requestor: dest,
                        selection,
                        target,
                        property: target,
                    },
                )
                .unwrap();
            owner.flush().unwrap();
            if incremental {
                for (index, chunk) in [&png[..8], &png[8..], &[][..]].into_iter().enumerate() {
                    next(&owner, &owner_wait, |event| match event {
                        Event::PropertyNotify(e)
                            if e.window == dest
                                && e.atom == target
                                && e.state == Property::DELETE =>
                        {
                            Some(())
                        }
                        _ => None,
                    })
                    .expect("acknowledgement of one X image chunk");
                    if pace == Owner::Stops && index == 1 {
                        // The reader can still be handling that chunk, which
                        // starts its wait again. Let time pass until it ends.
                        while !reader.is_finished() {
                            passed.fetch_add(STALL.as_secs(), Ordering::AcqRel);
                            std::thread::yield_now();
                        }
                        break;
                    }
                    if pace == Owner::Slow {
                        passed.fetch_add(PAUSE.as_secs(), Ordering::AcqRel);
                    }
                    publish(chunk);
                }
            }
            let received = reader.join().unwrap();
            drop(release);
            received
        });
        if pace == Owner::Stops {
            assert!(matches!(received, Err(Error::Unavailable)));
        } else if limit < png.len() {
            assert!(matches!(received, Err(Error::TooLarge)));
        } else {
            assert!(matches!(received,Ok(Image::Encoded(bytes)) if bytes==png));
        }
    }

    // The Wayland selection's pipe has the same progress and byte checks
    // independent of which compositor announced its MIME types.
    for (limit, cancel) in [(1, false), (png.len(), false), (png.len(), true)] {
        let (mut tx, rx) = UnixStream::pair().unwrap();
        tx.write_all(png).unwrap();
        drop(tx);
        let got = receive(rx, limit, &Wait::new(&|| cancel, &Instant::now));
        if cancel {
            assert!(matches!(got, Err(Error::Unavailable)));
        } else if limit == 1 {
            assert!(matches!(got, Err(Error::TooLarge)));
        } else {
            assert!(matches!(got,Ok(Image::Encoded(bytes)) if bytes==png));
        }
    }

    let (mut tx, rx) = UnixStream::pair().unwrap();
    let polled = Cell::new(false);
    // With no writer progress, the next poll slice must observe a stop.
    assert!(matches!(
        receive(
            &rx,
            png.len(),
            &Wait::new(&|| polled.replace(true), &Instant::now)
        ),
        Err(Error::Unavailable)
    ));
    // Neither the end of the stream nor a byte arrives before the wait ends.
    let start = Instant::now();
    let passed = Cell::new(Duration::ZERO);
    let quiet = || start + passed.replace(passed.get() + PAUSE);
    assert!(matches!(
        receive(&rx, png.len(), &Wait::new(&|| false, &quiet)),
        Err(Error::Unavailable)
    ));
    // Every read is slow. Together they take many times longer than one wait.
    tx.write_all(png).unwrap();
    drop(tx);
    let passed = Cell::new(Duration::ZERO);
    let clock = || start + passed.get();
    let slow = SlowRead(&rx, &passed);
    let got = receive(slow, png.len(), &Wait::new(&|| false, &clock));
    assert!(matches!(got, Ok(Image::Encoded(bytes)) if bytes == png));
    assert!(passed.get() > 2 * STALL);
}

struct SlowRead<'a>(&'a UnixStream, &'a Cell<Duration>);

impl AsFd for SlowRead<'_> {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl Read for SlowRead<'_> {
    fn read(&mut self, dst: &mut [u8]) -> std::io::Result<usize> {
        let count = self.0.read(&mut dst[..8])?;
        self.1.set(self.1.get() + PAUSE);
        Ok(count)
    }
}
