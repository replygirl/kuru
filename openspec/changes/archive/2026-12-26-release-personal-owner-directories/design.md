## Context

A Win32 process retains its working directory for its whole lifetime. The owner can release all database and lock handles while that extra handle survives final process teardown.

## Decisions

Use the native system directory that the platform already resolves for owned Windows launches. Only the independent personal owner needs this exception. Keep the validated personal path in the explicit arguments and recheck its identity as before. Continue to resolve a project owner against its existing project directory.

## Integration contract

The memory service resolves the personal identity before selecting an owner directory. Its native spawn passes the same validated path, data root and scope arguments as before. The platform supplies an absolute system path using its existing Windows API. The two-starter fixture checks the directory decision and writes through both clients. No identity, endpoint or wire type changes.

## Risks and trade-offs

Propagate failure to obtain a system directory before spawning anything. Never substitute a caller directory. Use the existing Windows owner fixture to check that the launch directory is independent of the data root, without relying on the scheduler to reproduce the small teardown window.
