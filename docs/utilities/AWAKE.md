# Awake

## Use the utility

Open **Awake** and choose **For a set time** or **Until turned off**. Select **Keep the display on** only if you need the screen to stay lit. Start the session and check the displayed status. Use **Turn off** to release it at any time. Quitting the app also releases it. If the OS declines the request, check Diagnostics for capability availability.

## Implementation and verification

**Strategy.** `forgetoys_core::awake` owns the request state machine (off, timed 1–1,440 minutes, indefinite; optional display) and the lease lifetime; the host supplies a platform lease and a timer thread that exists only while a timed request is active. macOS: `IOPMAssertionCreateWithName` with `PreventUserIdleSystemSleep`, or `PreventUserIdleDisplaySleep` when the display should stay on (public IOKit). Linux: XDG Desktop Portal `Inhibit` (flags suspend, plus idle for the display), released by closing the portal request.

**Upstream references.** [Awake Manager.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/awake/Awake/Core/Manager.cs) and [Program.cs](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/awake/Awake/Program.cs): indefinite, timed, until-a-time and keep-screen-on modes over `SetThreadExecutionState`. Reimplemented on the native power APIs; "until a time" is expressed as a timed request.

**Guarantees.** Every new request releases the previous lease first; a rejected request (invalid duration or refused by the system) leaves nothing held. The lease is released on expiry, on Turn off, when Awake is disabled, when the app quits, and when the host state is dropped. The last form values are remembered; a lease is never restored at startup. No simulated input, no privileged helper, no permission prompts.

**Verification.** Core: timed, indefinite, off, expiry, mode switching (never two leases), invalid durations, refusal, release on drop. Host: release on disable, replacement and drop. Real app on macOS: assertion visible in `pmset -g assertions` while on (`PreventUserIdleDisplaySleep` when the display option is set) and gone after the app quits. Linux portal path: type-checked only.

| Capability | macOS | Linux |
| --- | --- | --- |
| Keep awake (timed, indefinite) | Implemented, verified | Implemented (portal), type-checked only; fails closed if the portal is missing |
| Keep display on | Implemented, verified | Implemented (portal idle flag), type-checked only |
