# Murmur

Push-to-talk dictation desktop app (Tauri 2: Rust backend in `src-tauri/`, React
19 + TypeScript webviews in `src/`). It captures the mic, transcribes with Whisper
(local whisper.cpp or an optional remote server), polishes the text, and pastes
it at the OS cursor. macOS is the primary platform.

## Stack & entry points

- Rust stable, edition 2021, crate `src-tauri/` (lib `murmur_lib`).
  - `lib.rs`: Tauri builder, commands, tray, `start_dictation` /
    `stop_dictation`, `handle_trigger`, `apply_trigger_key`.
  - `state.rs`: `AppState` and the `DictationState` FSM, plus event emitters.
  - `audio.rs` (cpal capture), `transcribe.rs` (whisper-rs + remote client),
    `polish.rs`, `inject.rs` (clipboard + synthetic paste), `config.rs`,
    `history.rs`.
  - macOS only: `mic.rs` (AVFoundation mic authorization), `fnkey.rs` (fn-key
    CGEventTap + IOHID Input Monitoring).
- Node 18+ (CI uses 22), TypeScript ~5.8, Vite 7, Vitest 4, Testing Library.
  - `src/components/App.tsx` gates `Onboarding` vs `Dashboard`;
    `src/overlay/main.tsx` is the floating overlay.

## Commands

| Task | Command |
|---|---|
| build | `npm run build` (must run before `cargo` builds: `generate_context!` embeds `dist/`) |
| test | `npm test` and `cd src-tauri && cargo test --lib` |
| run locally | `npm run tauri dev` |
| lint/format | none configured; `npx tsc --noEmit` is the type gate |

## Conventions

- Bump the version in `package.json`, `src-tauri/Cargo.toml` and
  `src-tauri/tauri.conf.json` together.
- Keep `src-tauri/src/state.rs` `DictationState` and `src/state/dictation.ts` in
  sync (a serialization test guards the Rust side).
- New config fields go in both `config.rs` and `src/state/config.ts`
  (`CONFIG_DEFAULTS` too), relying on `#[serde(default)]` for old files.
- Anything that calls macOS text-input or AppKit APIs (enigo paste included) runs
  on the main thread via `app.run_on_main_thread`. Calling it off-thread
  hard-crashes macOS 14+ (`lib.rs` inject block).
- On macOS, never open a cpal input stream before `mic::authorized()` is true.
  Use `mic::request()`, because the cpal probe re-prompts repeatedly.
- Never call the Accessibility prompt from the per-dictation path (`inject.rs`).
  Surface `inject:needs-permission` to the UI instead.
- Input Monitoring status comes from `fnkey::access_granted()`
  (`IOHIDCheckAccess`). A tap that gets created successfully does not prove the
  permission was granted.
- Whisper decode params: check the vendored whisper.cpp defaults (whisper-rs-sys)
  before "fixing" a parameter. Several have non-obvious defaults; see
  `docs/dev-loop-learnings/`.
- Commits are atomic per concern; the pre-commit hook runs the relevant suites.

## Critical / security paths

- `src-tauri/tauri.conf.json` `bundle.macOS` (signing identity, hardened runtime,
  entitlements) and `src-tauri/Info.plist`: changes here alter macOS TCC
  behaviour. Verify on a real Mac using the universal release artifact, not a
  dev build.
- `src-tauri/src/mic.rs`, `fnkey.rs`, `inject.rs` and the permission UI in
  `Onboarding.tsx` / `Dashboard.tsx`.
- `tauri.conf.json` `plugins.updater.pubkey`: never change it without rotating
  the release signing secret in lockstep.
- `polish.rs` cloud provider and `transcribe.rs` remote client: the only paths
  that send user text or audio off the device.

## Context pointers

- Decisions: `docs/decisions.md`
- Dev-loop learnings: `docs/dev-loop-learnings/` (format and retrieval in its `README.md`)
- Also read by other agents: `HERMES.md` (architect brief; it points here and
  does not repeat this contract). Both files are new as of this onboarding.
