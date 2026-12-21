# Contributing to LotsOfUs

For a typo, submit a small pull request. For a new protocol or a breaking change, start with an issue or discussion covering goals, alternatives and the impact on existing clients.

## 1. Choose a workflow

While the owner is the only contributor, the owner publishes directly to `main` after applicable checks. External contributors always open pull requests. Once the first external contributor joins, the owner also uses branches and review. Never force-push shared history.

Fork the project on GitHub. In your clone, `origin` points to your fork and `upstream` to the main repository. If working in the shared repository with write access, substitute `origin` for `upstream`. Check the actual remote URLs.

```sh
git remote -v
git fetch upstream
git switch -c fix/42-nickname-length upstream/main
```

Use a short branch name starting with `feat/`, `fix/`, `docs/` or `test/`. For a local repository with an existing main commit, try `git switch -c docs/client-guide main`. External contributors must work on a branch.

## 2. Implement and verify

Use TDD for behavior changes. Demonstrate the expected failure, make the smallest change that passes, then refactor and rerun checks. Follow [README](README.md) and [Quality](QUALITY.md). Preserve thresholds and diagnostics. Investigate differences before updating reference fixtures.

| Change | Evidence for review |
|---|---|
| Engine or API | Failing and passing test, formatting, Clippy, tests and coverage |
| UI | Widget tests, analysis, synthetic screenshots, accessibility and theme checks |
| External contract | Specification, vectors, two-way tests in another language, version compatibility and migration plan |
| Simulator or replication | [Docker suite on your Linux machine](simulator/README.md), scenario version, parameters, missing and unexpected counts and negative control |
| Architecture | Numbered decision in `docs/adr` covering context, alternatives, decision and consequences |
| Documentation | Verified links, commands and expected example output |
| Release | Version, revised READMEs and changelog, release check results |

Write documentation, UI text and comments in English. Support all Unicode scripts in nicknames. Document every handwritten declaration, including private helpers and tests. Explain each callable's purpose, each parameter by name, result on completion, relevant errors and side effects.

Keep real keys, recovery phrases, local data and conversations out of patches and reports. Report potential vulnerabilities privately through an available maintainer channel. Do not post sensitive details publicly.

## 3. Submit the pull request

Check `git status --short`. Stage only related files. Inspect `git diff --cached --check` and `git diff --cached` before committing.

```sh
git commit -m "fix(core): validate nickname length in UTF-8 bytes"
git push -u origin HEAD
```

Open a pull request against the project's `main` branch. Fill out the [template](.github/pull_request_template.md) and link the issue when available. Describe user impact, reproduction, checks and compatibility. Keep unrelated changes separate.

## 4. Review and merge

1. Address feedback and CI failures on the same branch. Update from main before resolving conflicts. Rerun checks after changes.
2. Maintainers verify reproducibility, tests, compatibility, privacy and scope. Involve a specialist for cryptography or external formats. External pull requests must run without CI secrets.
3. After applicable checks pass and a maintainer approves, use Squash and merge. Retain issue links and migration notes. Verify main before closing the issue. Roll back with a separate tested `git revert` change.

The owner configures GitHub permissions and branch protection separately.

## 5. Release checklist

Rewrite the root README in the release commit or pull request. Use this order throughout the project.

1. Users need current features, launch instructions, limitations and data implications.
2. Developers need dependencies, verified commands, the public API, specifications and an independent client example.
3. Contributors need a submission process and verifiable acceptance criteria.

Update affected component READMEs and [CHANGELOG.md](CHANGELOG.md). Synchronize application versions in both Cargo manifests and lockfiles, Flutter's pubspec and the interop npm manifest and lockfile. Version the API, block format and network protocol independently. Run `./tools/check-release.ps1` from the root to check headings and versions. Maintainers review the content and run examples before release.

## Publishing a version

Increase the application version and Android build number for a new release. Run the release checks and update the change notes. Four independent build paths gate publication. Only pushes and manual runs on the original main branch can publish. The signing job receives only the unsigned APK and environment secrets. GitHub Pages serves the verified web tree. GitHub Releases uses the application tag, for example `v0.21.0`, and includes three native downloads and SHA256SUMS.txt. Never move a published tag or replace published assets. A repeated version keeps its existing release.
