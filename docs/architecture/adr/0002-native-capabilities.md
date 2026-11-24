# 0002 · Capability-led native adapters

**Status** · Proposed

**Context** · Desktop security policies, window controls, global input and capture differ by session. Native Wayland clients have compositor-owned policy.

**Decision** · Runtime-check each operation, return typed deny/unavailable reasons and select approved native adapters. Use public macOS APIs with normal prompts. Keep X11 and native Wayland independent. Prefer standardized portals and add any explicitly installed compositor integration as its own capability after review.

**Alternatives considered** · Compile-time platform flags alone cannot detect runtime policy. A shell-command compatibility layer would merely relocate platform-specific assumptions and increase process and validation overhead.

**Consequences** · Equal utility inventories can legitimately expose different subsets. Unit tests simulate negative paths, while real desktop sessions establish permission, activation and cleanup evidence. Future Windows support can satisfy some capability contracts independently.
