# Proposal

## Why

`online_doctor::online_doctor_lists_only_the_selected_catalog_and_never_writes` failed on Windows at 378f9491e (run 51725488625, job 159902530921) after every doctor report had passed its checks. The error came from the HTTPS fixture. It sends a response, then a TLS closing alert, and records any error from that second step as a transport failure.

The client may leave as soon as it has what it needs. `read_notice` returns on an error status without reading the body, and the `local-diagnostics` spec requires requests to stop on completion or failure. RFC 9112 section 9.8 lets a client close without waiting for the server's alert and tells servers to expect it. The fixture therefore asserted a race it does not control. Its failure list began as diagnostics in #266, and #333 made the doctor test require it to be empty.

The doctor test also reads that list as soon as the last command exits, while the fixture may still be ending the final connection. A real failure there can go unseen.

## What Changes

- `apps/kuru-tui/tests/support/notice_https.rs`: write and flush the whole response first, and record any failure there. TLS writes can return with data still buffered, so the flush keeps a lost response from being reported as a closing error. Then send the closing alert. A connection the client has already closed ends the exchange normally, and any other closing error is still recorded. Closing the fixture lets accepted connections end before it returns the list.
- `apps/kuru-tui/tests/support/online_doctor.rs`: read the list from the closed fixture. Add a test over real TLS where the client resets the connection after a complete response and before the server closes it. Add a second test that checks lost responses and other closing errors are still recorded.

The doctor assertions stay as they are.

## Impact

Test support only. The terminal notice suites share this fixture and print its failure list in their diagnostics. No product code, dependency, time limit or CI selection changes.
