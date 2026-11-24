# 0004 · Deferred extension isolation

**Status** · Proposed

**Context** · Third-party utility code can see assets, invoke OS operations or outlive a user gesture if it shares host privileges.

**Decision** · Built-ins are compile-time registered. Defer third-party loading and sandbox runtime choices. Later proposals must demonstrate brokered least privilege, confinement, lifecycle cleanup and manifest provenance before enabling any package or binary.

**Alternatives considered** · Dynamic native libraries share the host address space. Same-user external processes offer crash containment but retain user authority. A Wasm sandbox can restrict host imports but adds its own runtime and still requires permission, resource and update controls.

**Consequences** · No early plugin ABI compatibility promise or unused plugin infrastructure. New sandbox/protocol work requires a fresh ADR, review, and hostile-plugin testing.
