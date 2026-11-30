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
