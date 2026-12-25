# Design

## Context

Windows process ownership already uses a single `CreateProcessW` with explicit inherited handles and an owned Job. The platform package is the only place for unsafe Windows interop. Microsoft documents [AppContainer access checks](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer). Its newer execution container uses the [two-step process security environment interface](https://github.com/microsoft/mxc/blob/947f4f5f63b2de3cc814c05f6b992f0a22540e8b/src/mxc-sdk/src/backends/process_container/common/secenv.rs).

## Goals / Non-Goals

Determine what each stock Windows runner can enforce, isolating native proof from application support. Exercise only controlled paths, listeners, command text and fixture subjects. Keep application imports, configuration, packaging and credentials out of scope.

## Decisions

- Resolve the native environment exports at runtime from the system directory. Check support for path denial and the schema version. Keep the resulting handle alive with the existing Job. The older [experimental process launcher](https://learn.microsoft.com/en-us/windows/win32/secauthz/createprocessinsandbox) cannot accept the explicit inherited handles required by the harness.
- Encode only the tested fields from the [Microsoft PSEC schema](https://github.com/microsoft/mxc/blob/947f4f5f63b2de3cc814c05f6b992f0a22540e8b/external/windows-sdk/ProcessSecurityEnvironment.fbs) with a pinned FlatBuffers library. Pulling in an entire multi-platform execution SDK would add unneeded policy engines, telemetry and lifecycle code.
- Probe an explicit denied descendant, a newly introduced nested protected component, private records and listeners. Keep the policy fixture isolated. Classic package ACL grants would change the host's workspace permissions and inheritance. A snapshot plus publication would copy the tree on each launch, lose live in-place visibility and require collision-safe publication of arbitrary filesystem effects after cancellation. It cannot provide the same semantics here.

## Risks / Trade-offs

- [Incomplete path coverage] → A native exact-path rule does not establish name-based filtering. Distinguish missing rules in the probe result and withhold application support.
- [Missing Windows facilities] → Check actual exports and capability flags, preserve explicit native errors, and exercise refusal separately on both Windows architectures.
- [Lifetime] → Attach restrictions to atomic process creation. Reuse the ordinary Job, exit, cancellation and handle-list path with the environment retained through observation. The Job itself needs a different order, described below.

## Native behavior found on Windows Arm64

- A process with a security environment does not join the Job named in its creation attributes. `CreateProcessW` succeeds and Windows uses a Job of its own, so terminating ours stopped nothing. Restricted launches therefore start suspended, join the owned Job and then resume. Microsoft's runner uses the same order. Any later product launch needs it too.
- Windows moves `TEMP`, `TMP` and `LOCALAPPDATA` into a package directory below the supplied `LOCALAPPDATA`. A caller cannot choose the exact scratch directory, only its parent.
- The launch requires `SystemRoot` and `LOCALAPPDATA` in the child's environment, as [Microsoft's launch diagnostics](https://github.com/microsoft/mxc/blob/947f4f5f63b2de3cc814c05f6b992f0a22540e8b/src/mxc-sdk/src/backends/process_container/common/launch_diagnostics.rs) describe.

## Integration contract

The platform proof is opt-in and test-only. No production mode or user-provided source can select it. Build the security environment from local fixture paths and use the ordinary checked spawn API. Parent-owned synthetic records, a named pipe and a loopback listener provide observable controls. Exercise launch and output under stock Windows PowerShell with its standard modules and a finite child environment. A controlled unsupported case leaves a marker absent. Test reports distinguish host capability, actual enforcement and incomplete protection.
