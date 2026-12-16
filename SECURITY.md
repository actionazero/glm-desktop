# Security Policy

## Supported versions

Only the latest published GLM Desktop release receives security fixes.
Older minor or patch releases are considered unsupported as soon as a newer
release is published. Security fixes are shipped in a signed release with a
detailed entry in `docs/CHANGELOG.md`.

## Reporting a vulnerability

**Please do not open a public issue for a vulnerability.**

Use the repository's private GitHub Security Advisories form:

<https://github.com/actionazero/glm-desktop/security/advisories/new>

The report and the discussion stay private until a fix is published. If you
cannot use GitHub, you may contact the maintainer through the PGP key listed in
the README (`Action Azero <actionazero@gmail.com>`, fingerprint
`ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92`) and encrypt sensitive details with
that key.

Please include when possible:

- the installed version (`glm --version` or Settings → About);
- the operating system and installation channel (local Arch package, AppImage,
  local build);
- reproduction steps and the estimated impact;
- sanitized evidence (logs, screenshots) **without secrets**: never attach API
  keys, tokens, passwords or keyring contents.

### Response commitments

- Acknowledgement within **72 working hours**.
- Triage and remediation plan within **7 working days** for actionable reports.
- Coordinated disclosure: an advisory and a fixed version are published before
  any public disclosure, with credit if requested.

## Scope

In scope:

- the GLM Desktop desktop application (Tauri backend and React UI);
- the local OpenAI-compatible HTTP server (`glm-server`), including
  authentication, tool allowlist/blacklist enforcement and relayed tool calls;
- the `glm` CLI, configuration/data handling and backup/restore bundles;
- application connectors (`glm-connect`), MCP client/server, ArtCraft
  integration (official MCP servers, tool classification, approvals and
  artifact collection), updater verification and release scripts;
- local SQLite migrations, secret storage integration (Secret Service) and
  sandboxed tools.

Out of scope:

- vulnerabilities in third-party providers, models, remote APIs or upstream
  dependencies themselves (report them upstream; we track them with
  `cargo audit`, `cargo deny` and `pnpm audit`);
- vulnerabilities in the ArtCraft applications or ArtCraft Studio themselves
  (report them to their upstream projects; GLM Desktop only integrates their
  documented CLI/MCP interfaces);
- attacks requiring physical access to an unlocked machine, malware already
  running with the user's privileges, or social engineering;
- denial-of-service against local services, unrealistic resource exhaustion
  without a concrete security impact, or missing hardening headers on
  localhost-only endpoints without demonstrated impact;
- issues already documented as known limitations in `README.md`,
  `docs/ARTCRAFT.md` or `docs/CHANGELOG.md`.

## Verifying releases

Release artifacts are accompanied by `SHA256SUMS` and detached OpenPGP
signatures (`.asc`). The project signing key and verification commands are
documented in [README.md](README.md#vérifier-les-téléchargements) and
[packaging/glm-desktop-signing.asc](packaging/glm-desktop-signing.asc).

The built-in updater additionally verifies a Minisign signature with the
embedded public key before accepting a package; a SHA256 published alongside
the artifact is never treated as sufficient provenance on its own.
