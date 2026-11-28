# File Locksmith

File Locksmith starts disabled. Choose or drop local files or directories and run a scan. Refresh runs a new snapshot. Each row gives a selected entry, process name, PID, owner UID, reference type and observed count. The result covers visible references at scan time. Deletion also depends on filesystem and access rules.

## Upstream and native APIs

The pinned PowerToys implementation combines Windows system handle enumeration and duplicated handles with process module inspection and ownership lookup. Its tests cover process discovery, handles and path matching. ForgeToys uses these distinctions for independent test design. The Explorer integration, elevation and process-ending actions are outside this scope. [Pinned File Locksmith](https://github.com/microsoft/PowerToys/tree/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/FileLocksmith) · [Native query implementation](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/FileLocksmith/FileLocksmithLibInterop/NtdllExtensions.cpp) · [Pinned tests](https://github.com/microsoft/PowerToys/blob/e84973c4f3724eeedd34d836559dac32734c3e22/src/modules/FileLocksmith/FileLocksmithCLI/tests/NtdllExtensionsTests.cpp)

| Platform | Sources and limitations |
| --- | --- |
| macOS | libproc enumerates same-user processes and uses vnode descriptor and VM region records. It provides open handles and file-backed mappings. Reliable advisory lock attribution is unavailable from the chosen interfaces. Results use the effective UID reported by libproc. |
| Linux | procfs uses descriptor metadata and numeric device/inode fields from `maps`. An advisory lock is reported only for a visible, held `FLOCK` or POSIX record in `fdinfo` that identifies the observed PID and the same file. Duplicate observations of a lock range collapse into one. OFD locks with no reliable PID and globally hidden locks remain outside coverage. Ownership and scoping use procfs directory ownership, which can hide nondumpable processes. |
| Diagnostic comparison | `lsof` was used for a controlled macOS child in verification only. The application uses its native adapter directly. |

The existing locked `libc` crate supplies Unix APIs and Apple SDK records provide the remaining libproc layouts. There are no dependency or lockfile changes and no packaged diagnostic utility. [Apple proc records](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/proc_info.h) · [Linux procfs](https://www.kernel.org/doc/html/latest/filesystems/proc.html) · [Linux fdinfo](https://man7.org/linux/man-pages/man5/proc_pid_fdinfo.5.html)

## Scope and safety

- The platform picker or a dashboard drop supplies up to 32 paths. Directory traversal uses open directory descriptors and no-follow lookups. It skips symlinks, special files and nested mounts. It inspects the selected directory and up to four descendant levels. It visits up to 2,048 entries and stores at most 1,024 distinct regular-file and directory identities. The same device and inode match through hard-link names.
- Each adapter snapshots at most 1,024 PIDs with a cap of 4,096 descriptor or mapping records per process and 512 grouped results. Linux also caps bytes read per procfs record. Counts represent observed descriptors, mapped regions or attributed advisory lock ranges. Mapping counts can contain several segments of one file.
- macOS rechecks the process start timestamp and UID. Linux revalidates start time and ownership via its original open process directory. References from a replaced or exited PID are discarded together. Descriptors and mappings can change between reads, and file identity is a metadata snapshot. Unobservable references can still exist.
- The scan reports selection limits, inaccessible files, restricted or changing processes, truncation and timeout. It uses a four-second cooperative deadline and a single worker. If a kernel call remains blocked, the UI reports a timeout after a short grace period. The draining worker retains its slot until the call returns. Cancel, clear, disable, navigation and window close discard results and signal cancellation.
- Operations inspect metadata only. The page receives display labels and process fields, with no absolute paths in results. The host rejects renderer-supplied paths and PIDs. There is no process signalling, permission escalation, background monitoring, persistence or unlock action. Settings v5 preserves prior preferences and defaults File Locksmith to off.

See [platform evidence](../testing/PLATFORM_MATRIX.md#stage-43-file-locksmith) and [performance budgets](../PERFORMANCE_BUDGETS.md#file-locksmith). Kernel visibility differs by OS, user identity, sandbox, namespace and filesystem.
