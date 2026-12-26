# Dependencies

## Blocked by

- [x] `connect-telegram-messages` — bounded Telegram polling, installation and loopback fixture *(archived 2026-12-23)*

## Soft-blocked by

None.

## Siblings

`manage-messaging-access` owns persistent account decisions. `serve-telegram-sessions` will use this inbox after those decisions are available. The inbox acts only on delivery order and caller acknowledgements, independent of local accounts, provider work or project memory.
