# Releasing

How to publish a RustBlade release. Each step comes from something that happened while publishing 0.1.0 (`docs/PROGRESS.md`, "Release 0.1.0").

## Before the release

1. **CI is green on `main`.** The `semver`, `public-api` and `publish-dry-run` jobs matter most here.
2. **The weekly scheduled run is green, or run it now** (Actions → Scheduled → Run workflow). This covers the Laravel conformance comparison and fuzzing.
3. **Version.** Set `version` in the root `Cargo.toml` (`[workspace.package]`), and update the `version = "…"` of the internal dependencies:
   - `rustblade-core` and `rustblade-macros` in `[workspace.dependencies]`;
   - `rustblade` in `crates/rustblade-axum`, `-actix` and `-laravel`.

   0.x: breaking changes need a new minor version (0.2 → 0.3); anything else is a patch.
4. **Changelog.**
   - Move `## [Unreleased]` into `## [X.Y.Z] - YYYY-MM-DD`, keeping an empty `## [Unreleased]` above it.
   - List every break under "Changed (breaking)", including template-language changes, which `cargo semver-checks` can't see.
   - Add the comparison link at the bottom.
5. **Release notes.** Update `docs/RELEASE-NOTES.md` for the version.
6. **Commit** as `Release X.Y.Z`, push, and wait for CI.

## Publishing

7. **A crates.io token**, made at crates.io → Account Settings → API Tokens:
   - **Scopes:** `publish-update` (plus `publish-new` if a new crate is being added).
   - **Crates:** restricted to `rustblade*`.
   - **Expiry:** short.

   The publishing account needs a **verified email address**.

   Keep the token out of chats and the repository. Put it in `~/.cargo/credentials.toml` as `[registry]` then `token = "…"`, or pass it as `CARGO_REGISTRY_TOKEN`.
8. **Publish in dependency order**, with a **fresh target directory**:

   ```sh
   export CARGO_TARGET_DIR=$(mktemp -d)   # a cached build of an older X.Y.Z broke 0.1.0's verification
   export CARGO_HTTP_MULTIPLEXING=false   # uploads from Docker dropped with "unexpected eof" without it
   export CARGO_NET_RETRY=5
   for c in rustblade-core rustblade-macros rustblade rustblade-axum rustblade-actix rustblade-laravel rustblade-cli; do
       cargo publish -p "$c" || break
   done
   ```

   - **If an upload fails,** check crates.io for that crate before retrying, then continue from it.
   - **Retry a dropped connection:** `rustblade-laravel` needed one retry for 0.1.0.
   - **Rate limit:** crates.io limits how many *new* crates an account can publish in a short time. A `429` response names the time to retry after. Existing crates aren't limited the same way.
9. **Check from outside the repository.** A new project that depends on `rustblade = "X.Y.Z"` from crates.io should render a template.
10. **Tag** the release commit: `git tag -a vX.Y.Z <commit> -m "RustBlade X.Y.Z"` and `git push origin vX.Y.Z`. The `Release` workflow creates the GitHub release from the changelog section.
11. **Record** the release in `docs/PROGRESS.md`, and revoke or let expire the token.

## After a release

- `cargo semver-checks` now compares with the version just published.
- Bump nothing until the next change: the next release picks its version in step 3.
