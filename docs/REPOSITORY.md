# Repository setup

Start with a private GitHub repository. Before connecting the local checkout, confirm the owner or organization, repository name, collaborators, and private security contact. Use the existing Git repository. Create an empty GitHub repository after approval and leave the initialization choices for README, license, and ignore rules unchecked.

An authorized maintainer can inspect `git remote -v` and `git branch --show-current`, then add the approved URL and push the existing branch with `git remote add origin <approved-url>` and `git push --set-upstream origin main`. Preserve local branches and historical commits. Review any other branches individually for sensitive material and maintenance relevance before pushing them.

## Proposed settings

| Setting | Proposed value |
| --- | --- |
| Visibility and metadata | Private initially. Proposed description is “Six offline desktop utilities for macOS and Linux.” Proposed topics are `desktop-app`, `macos`, `linux`, `tauri`, `rust` and `productivity`. Add a homepage only after the domain decision. |
| Default branch | `main`. Require pull requests, conversation resolution, and successful checks once the workflow has completed on all four targets. Restrict force pushes and branch deletion. Apply available ruleset features for the selected plan. |
| Ownership and access | Confirm GitHub identities and grant least privilege. Require reviews where staffing permits. Add CODEOWNERS only for maintainers or teams with write access. |
| Actions | Default to read-only tokens and pin third-party actions by full commit SHA. Keep release credentials out of pull-request jobs. |
| Advisories | Enable private vulnerability reporting when the selected repository visibility supports it. Otherwise maintain a private, monitored reporting channel. Review Dependabot alerts and access to dependency and secret scanning. |
| Releases | Keep releases and package publication disabled operationally until all release gates and artifact-specific license checks are reviewed. |

## Supply-chain preparation

The verification workflow builds from lockfiles, pins actions, and retains sanitized failure evidence. Record each artifact's target, source revision, toolchain, SHA-256 digest, inventory, and signing status before approval. Store the source SPDX inventory separately from a future package inventory.

After the hosted repository exists, review the OpenSSF Scorecard checks against the approved repo settings and expected visibility. Adopt build provenance bound to the source revision and artifact digest through a trusted build service before publishing. Verify attestations during release review. Record any accepted limitations without assigning a Scorecard result or SLSA level before evidence exists. [OpenSSF Scorecard checks](https://github.com/ossf/scorecard/blob/main/docs/checks.md) · [SLSA specification](https://slsa.dev/spec/)
