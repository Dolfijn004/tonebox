# TovieIT completion lessons

## 2026-12-14 — Tonebox 0.1.24 (engine card + readable player bar)

- **Trigger:** a release was asked for in this repo while another session was working in the same
  folder. `git status` showed uncommitted work for 0.1.23, `Cargo.toml` was already bumped, a
  `cargo` build was running, and the installed exe was 0.1.23.
- **Next time:** before bumping the version, building the installer, or releasing, check for a
  parallel session: `git status`, the newest file times in `src/`, running `cargo`/`rustc`, and the
  installed exe's version. If any of them show work in flight, stop and ask; do not release a mix
  of half-finished work under a version number someone else is using.
- **Check:** the release waited, then shipped as 0.1.24 with both changes in one commit
  (`86850f9`), `cargo test` 123 passed, and the installed exe reported 0.1.24.
