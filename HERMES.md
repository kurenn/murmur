# Murmur

Desktop push-to-talk dictation app. Hold a trigger key, speak, release: audio is
captured in memory, transcribed by Whisper (local whisper.cpp, or an optional
OpenAI-compatible remote server), cleaned up by a polish pass, and pasted at the
OS cursor through the clipboard and a synthetic paste. Tauri 2 (Rust backend,
React 19 webviews). Primary target is macOS. Windows and Linux builds ship but
get less testing, and Linux/Wayland has known gaps (issues #2-#6).

Architect brief. The implementer contract is `CLAUDE.md`; this file does not
repeat it.

## Stack & entry points

- Rust (stable) crate `src-tauri/` (`murmur_lib`); app wiring, tray, triggers and
  commands in `src-tauri/src/lib.rs`; dictation FSM in `src-tauri/src/state.rs`.
- React + TypeScript 5.8 + Vite 7 in `src/`; two windows, `main` (dashboard /
  onboarding, `index.html`) and `overlay` (`overlay.html`).
- whisper-rs 0.16 (whisper.cpp; Metal on macOS), cpal (mic), enigo + arboard
  (paste), tauri-plugin-global-shortcut, tauri-plugin-updater.
- macOS-only modules: `mic.rs` (AVFoundation mic auth), `fnkey.rs` (CGEventTap fn
  key + IOHID Input Monitoring check).
- `server/`: optional Python Whisper server. `docs/`: GitHub Pages landing site
  (served from `main:/docs`; it is not project documentation, apart from
  `docs/decisions.md` and `docs/dev-loop-learnings/`).

## Commands

| Task | Command |
|---|---|
| build (frontend) | `npm run build` (`tsc && vite build` -> `dist/`, which the Rust build embeds) |
| test (frontend) | `npm test` (Vitest) |
| test (backend) | `cd src-tauri && cargo test --lib` (needs Tauri system deps; CI runs on macOS) |
| run locally | `npm run tauri dev` |
| release | push a `v*` tag; `.github/workflows/release.yml` builds macOS universal, Linux and Windows and publishes the GitHub Release plus updater `latest.json` |

CI (`.github/workflows/ci.yml`, macOS runner) runs build, Vitest and `cargo test
--lib`. The pre-commit hook (`.githooks/pre-commit`, installed by `npm install`)
runs the same suites for whatever is staged.

## Conventions

- Version lives in three places and is bumped together: `package.json`,
  `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` (the lockfiles follow).
- Rust is the single source of truth for dictation state; webviews only render
  `dictation:state` events. Keep `state.rs` and `src/state/dictation.ts` in sync.
- Config is one typed struct (`config.rs` <-> `src/state/config.ts`), camelCase
  on the wire, with `#[serde(default)]` so old config files keep loading.
- Default trigger is the fn (Globe) key on macOS (`config.rs`
  `trigger_key: "Fn"`); other platforms fall back to the `Alt+Space` global
  shortcut. User-facing copy that says "Hold ⌥ Space" is stale on macOS.
- Default model is `base` (`config.rs`), not `large-v3` as the README says
  (issue #7).

## Critical / security paths

- macOS permissions and signing: `src-tauri/Info.plist`, the `bundle.macOS`
  block in `src-tauri/tauri.conf.json`, `mic.rs`, `fnkey.rs`, `inject.rs`, and the
  permission UI in `src/components/Onboarding.tsx` and `Dashboard.tsx`. Every
  change here needs testing on a real Mac with the universal release build;
  single-arch dev builds have hidden signing bugs before (see decisions).
- Updater trust: the `plugins.updater.pubkey` in `tauri.conf.json` plus the
  `TAURI_SIGNING_PRIVATE_KEY*` release secrets. A wrong key bricks auto-update
  for every installed copy.
- Clipboard handling in `inject.rs`: the user's clipboard is overwritten and then
  restored 350 ms later.
- Privacy promise: audio is never written to disk or sent anywhere unless the
  user turns on the remote server or the cloud polish provider (`polish.rs`).
  Treat any new network path as a product-level decision.

## Context pointers

- Decisions: `docs/decisions.md`
- Dev-loop learnings: `docs/dev-loop-learnings/` (format and retrieval in its `README.md`)
- Also read by other agents: `CLAUDE.md` (implementer contract for Claude Code,
  the only coding agent this repo shows evidence of). Both files are new as of
  this onboarding; no earlier context file existed.
