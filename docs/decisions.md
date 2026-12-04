# Decisions

Dated, evidenced decision log. One entry per decision that shaped this repo
in a way future work (human or agent) needs to know about before changing the
same area. This is not a changelog, so routine implementation detail stays out.

Each entry cites its evidence so a later reader can verify it still holds.
Promotion bar: an explicit rationale in the source, or at least two
independent corroborating signals.

Keep entries short and greppable. A future task searches this file by keyword
and path and cites only the matched entries.

## 2026-06-16 — fn (Globe) key via CGEventTap is the default macOS trigger

- **Decision:** Make the fn key the default dictation trigger. It is captured
  by a listen-only CGEventTap on `FlagsChanged` (keycode 63 + SecondaryFn), not
  by the global-shortcut plugin. `Alt+Space` stays as the "Custom shortcut"
  option and is the effective trigger on non-macOS platforms.
- **Why:** The ⌥Space global shortcut (Carbon hotkey) silently stopped firing,
  which users saw as "dictation stopped capturing". The global-shortcut system
  also can't bind fn.
- **Scope:** `src-tauri/src/fnkey.rs`, `lib.rs` `apply_trigger_key`,
  `config.rs` `trigger_key`.
- **Evidence:** commit 85b1da5 (rationale in message).
- **Status:** active. Cost: requires the Input Monitoring permission.

## 2026-06-16 — Microphone authorization goes through AVFoundation, not cpal

- **Decision:** On macOS, check and request mic access with
  `AVCaptureDevice authorizationStatusForMediaType:` /
  `requestAccessForMediaType:`. `start_dictation` refuses to open a cpal stream
  until access is authorized.
- **Why:** Opening a cpal stream to trigger the prompt re-prompted repeatedly
  (about 8 times) while the decision was pending.
- **Scope:** `src-tauri/src/mic.rs`, `lib.rs` `start_dictation` /
  `request_microphone`.
- **Evidence:** commits 54bf141 and dcc1d94; rationale in the `mic.rs` header.
- **Status:** active.

## 2026-06-25 — Input Monitoring is read from IOHIDCheckAccess; the tap is created at launch anyway

- **Decision:** Report the Input Monitoring grant with
  `IOHIDCheckAccess(ListenEvent)`. Create the fn tap at launch (after
  onboarding) whether or not the grant exists. A grant given after launch is
  activated by a UI-driven app restart.
- **Why:** Creating a tap succeeds without the permission and silently limits
  it to the focused app, so it is a false-positive probe. Creating the tap is
  also what makes Murmur show up in the Input Monitoring list.
- **Scope:** `fnkey.rs`, `lib.rs` `apply_trigger_key` /
  `request_input_monitoring`, `InputMonitoringNotice` in `Dashboard.tsx`.
- **Evidence:** commits ac34659 and 3463a7c (rationale in messages and code
  comments).
- **Status:** active. Supersedes the "no restart" claim in 6f9ac3f.

## 2026-06-25 — Never prompt for Accessibility on the dictation path

- **Decision:** `inject()` returns an error when Accessibility isn't trusted,
  and the dashboard shows a one-time "grant + reopen" notice instead of the
  system dialog.
- **Why:** Prompting inside `inject` showed the modal on every dictation and
  could not help the running process.
- **Scope:** `inject.rs`, `PasteFailedNotice` in `Dashboard.tsx`.
- **Evidence:** commit 3ce4516; rationale in the `inject.rs` comment.
- **Status:** active.

## 2026-06-25 — Ad-hoc codesign the macOS bundle (`signingIdentity: "-"`)

- **Decision:** Have Tauri run a real `codesign -s -` instead of shipping the
  linker's default signature.
- **Why:** The linker signature on the universal (lipo'd) build was inconsistent
  across arches, so TCC never bound Accessibility or Input Monitoring grants.
- **Scope:** `src-tauri/tauri.conf.json` `bundle.macOS`.
- **Evidence:** commit dfbcb46 (rationale and Mac verification in message).
- **Status:** active, with a known defect. Tauri's default `hardenedRuntime:
  true` now applies, and the bundle has no entitlements, which blocks the
  microphone prompt (issue #12). See
  `docs/dev-loop-learnings/2026-11-30T2057Z-hardened-runtime-needs-audio-input-entitlement.md`.
  Superseded when Apple secrets are configured; see 2026-12-01 entry.

## 2026-12-01 — macOS release signing: Developer ID + notarization when secrets exist, ad-hoc otherwise

- **Decision:** The release workflow signs the macOS build with a Developer ID
  Application certificate, and notarizes it, only when the Apple secrets are
  configured (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
  `APPLE_SIGNING_IDENTITY`; plus `APPLE_API_KEY`, `APPLE_API_ISSUER`,
  `APPLE_API_KEY_P8` for notarization). A "Configure Apple signing (optional)"
  step exports them to `GITHUB_ENV` only when non-empty. With none set the
  release keeps the ad-hoc signature. A partial set fails the build, naming the
  missing secrets. The verify step checks `Authority=Developer ID Application`
  (and no `Signature=adhoc`), and `stapler validate` + `spctl` when notarized.
- **Why:** A stable code identity lets TCC keep Accessibility, Input Monitoring
  and mic grants across updates (ad-hoc signatures change per build).
  Notarization removes the Gatekeeper "Open Anyway" workaround. Opt-in is
  needed because Tauri's bundler treats `APPLE_*` variables that are set but
  empty as present, and `${{ secrets.MISSING }}` expands to an empty string, so
  listing the secrets directly in `env:` would break every release until all of
  them exist.
- **DMG:** The DMG is notarized and stapled in a separate "Notarize + staple
  DMG" step, because the bundler only signs it (tauri-bundler `dmg/mod.rs`) and
  Gatekeeper assesses the downloaded DMG. The step then replaces the unstapled
  copy tauri-action attached: it deletes the asset with the same name and
  uploads to the exact release id. The updater tarball is built from the
  already stapled `.app`, and `latest.json` never references the DMG.
- **Drafts:** Releases are created as drafts and stay drafts until the `publish`
  job runs after every leg's verification, because tauri-macos-sign ignores
  stapler failures. A failed leg leaves the release as a draft.
- **Single draft creator:** The draft is created once by a `create-release` job
  that runs before the build matrix, and its id is passed to every leg through
  tauri-action's `releaseId` input (`tagName` is kept for `latest.json` URLs).
  tauri-action v0 looks for a draft with the tag and creates one if none is
  found; that check-then-create is not atomic and GitHub allows several drafts
  per tag, so parallel legs can create duplicates and strand assets
  (tauri-apps/tauri-action#914). `create-release` reuses a single existing
  release for the tag and fails if there are several. `publish` publishes that
  exact id.
- **Release notes:** The notes are written by `create-release`. The macOS bullet
  switches to signed-and-notarized wording automatically when `APPLE_CERTIFICATE`
  and the three notarization secrets exist, and keeps the "Not notarized" text
  and install one-liner otherwise. The notes also say `base` is the default
  model (issue #7).
- **Signing without notarization:** Allowed. It gives a stable code identity, so
  TCC grants survive updates, but Gatekeeper still blocks first launch.
- **Identity:** `APPLE_SIGNING_IDENTITY` must be the certificate's common name,
  not its SHA-1.
- **Scope:** `.github/workflows/release.yml`, macOS matrix leg only. Linux and
  Windows are unchanged. `bundle.macOS.signingIdentity: "-"` stays as the
  fallback; `APPLE_SIGNING_IDENTITY` overrides it when present.
- **Evidence:** tauri-bundler 2.11 `bundle/macos/sign.rs` (certificate import,
  identity and notarization credential handling) and tauri-cli
  `interface/rust.rs` (`APPLE_SIGNING_IDENTITY` override read with `var_os`).
- **Status:** active. Not yet exercised on a real tagged release with secrets
  configured.
