# RustBlade: instructions for Codex

## GitHub: never reference other repositories' issues or PRs

Never write a reference to another repository's issue or pull request — `owner/repo#123`, or a github.com link to it — anywhere GitHub scans for cross-references:

- commit messages;
- issue and pull request titles, descriptions and comments;
- release notes, including changelog sections a release workflow copies into a GitHub release.

GitHub turns these into "referenced" entries on the other project's issue or PR timeline, which must not happen. Describe it in words instead ("the upstream route-lookup PR"), with no `#` number and no link. Check every commit message and GitHub text for this before committing or posting.

Files in a repository (docs, READMEs) aren't scanned and may keep such references.
