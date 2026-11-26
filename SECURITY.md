# Security reporting

Please report suspected vulnerabilities privately to the project maintainer through your existing contact channel. There is no public vulnerability intake or supported release while qualification is pending. Before the first public build, the maintainer must publish a monitored private intake channel and supported-version policy.

Include the commit or build, OS and compositor, capability and permission state, impact, and safe reproduction with disposable data. Omit secrets, real clipboard contents, private paths, and captured desktop data. Coordinate publication timing with the maintainer.

The planned response target after a public launch is acknowledgement within two business days and initial triage within seven business days. Severity, affected versions, workarounds, fixes, and coordinated disclosure dates are tracked privately. See the [threat model](docs/security/THREAT_MODEL.md) for boundaries and release gates.

The source build uses a locked dependency graph. Local security checks cover Rust and npm advisories, licenses, dependency boundaries, Git history secrets, and a source SPDX inventory. Linux production packaging stays blocked by RUSTSEC-2024-0429. [Development and release checks](docs/DEVELOPMENT.md)
