# Security and privacy

## Threat model

Skill metadata, repository paths, prompts, tool arguments and feedback can contain malicious instructions or secrets. Local skill scripts can perform arbitrary actions if executed. A global hook runs with the user's privileges and can affect every local Codex session. Treat these as distinct trust boundaries.

## Controls

- Parse bounded frontmatter without executing scripts, YAML tags or embedded commands. Limit file size, directory depth and scan counts. Hook and MCP tool work also have deadlines.
- Canonicalize paths, restrict scans to approved roots and reject traversal or symlink escape. Preserve provenance and scope for duplicate names.
- Treat descriptions as untrusted text. Hook context contains only validated identifiers, paths and fixed-format reasons. Never promote raw descriptions or prompt text into developer instructions.
- Avoid raw prompt, command, tool output and secret logging. Opt in to minimal local feedback. Provide retention, inspection and deletion controls.
- Use parameterized SQL, safe migrations, restrictive local file permissions and bounded queries. Keep MCP on stdio for the MVP. Do not expose a network listener.
- Installer changes require a preview hash, explicit approval and restricted backups. The installer rejects managed symlinks and unsafe directory permissions. Preserve unrelated settings, detect concurrent edits and roll back only owned changes when safe.
- Never bypass hook trust, approvals or sandbox controls. Hooks are advisory and do not enforce security policy. Fail open with a local diagnostic if advice fails.
- No telemetry, external embeddings or paid API calls by default. Any later network feature requires a separate review and opt-in.

## Verification planned

Test hostile YAML, oversized files, symlink cycles and escapes, duplicate names, SQL injection strings, malicious descriptions, malformed hook input, concurrent writes, installer drift and rollback. Confirm logs contain no raw prompt or credentials. Review dependencies and release artifacts before distribution.
