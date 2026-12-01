// config.ts — typed mirror of the Rust Config (src-tauri/src/config.rs).
// The renderer hydrates from get_config and persists via set_config. In a plain
// browser (no shell) it returns defaults and no-ops on save.

import type { ThemePrefs } from "../design-system/theme";
import { THEME_DEFAULTS } from "../design-system/theme";
import type { OverlayShape } from "./dictation";

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export type Compute = "CPU" | "GPU";
export type TriggerMode = "Push-to-talk" | "Toggle";
/** "Fn" → hold the Globe/fn key (macOS); "Hotkey" → the `hotkey` accelerator. */
export type TriggerKey = "Fn" | "Hotkey";

/** Remote Whisper server (OpenAI-compatible /v1/audio/transcriptions). */
export interface RemoteTranscribe {
  enabled: boolean;
  endpoint: string;
  model: string;
  apiKey: string;
}

export interface AppConfig {
  userName: string;
  onboarded: boolean;
  model: string;
  compute: Compute;
  triggerMode: TriggerMode;
  /** What fires dictation: "Fn" (hold the Globe/fn key, macOS) or "Hotkey" (the accelerator). */
  triggerKey: TriggerKey;
  hotkey: string;
  overlayShape: OverlayShape;
  autoDetectLanguage: boolean;
  language: string;
  micDevice: string;
  /** Vocabulary biased into transcription — names, jargon, product names. */
  dictionary: string[];
  /** Opaque to the UI for now (no auto-edit provider screen yet) — round-tripped verbatim. */
  polish: Record<string, unknown>;
  /** Remote transcription server; off → fully local. */
  transcribe: RemoteTranscribe;
  theme: ThemePrefs;
}

export const CONFIG_DEFAULTS: AppConfig = {
  userName: "",
  onboarded: false,
  model: "base",
  compute: "GPU",
  triggerMode: "Push-to-talk",
  triggerKey: "Fn",
  hotkey: "Alt+Space",
  overlayShape: "pill",
  autoDetectLanguage: true,
  language: "English",
  micDevice: "default",
  dictionary: [],
  polish: {
    mode: "auto",
    ollama_endpoint: "http://localhost:11434",
    ollama_model: "llama3.2:3b",
    cloud_endpoint: "https://api.openai.com",
    cloud_model: "gpt-4o-mini",
    cloud_key: "",
  },
  transcribe: {
    enabled: false,
    endpoint: "http://localhost:8000",
    model: "whisper-1",
    apiKey: "",
  },
  theme: THEME_DEFAULTS,
};

/** Modifier name → macOS glyph (shared by the hotkey editor and trigger labels). */
export const KEY_GLYPH: Record<string, string> = {
  alt: "⌥",
  option: "⌥",
  cmd: "⌘",
  command: "⌘",
  super: "⌘",
  meta: "⌘",
  ctrl: "⌃",
  control: "⌃",
  shift: "⇧",
};

export const isMacPlatform = (ua = typeof navigator !== "undefined" ? navigator.userAgent : ""): boolean => /Mac/.test(ua);

/**
 * What actually fires dictation. Mirrors `apply_trigger_key` in src-tauri/src/lib.rs:
 * the fn key only on macOS with triggerKey "Fn"; everything else uses the hotkey.
 */
export function effectiveTrigger(
  cfg: Pick<AppConfig, "triggerKey" | "hotkey">,
  mac = isMacPlatform(),
): { kind: "fn" } | { kind: "hotkey"; accelerator: string } {
  if (mac && cfg.triggerKey.toLowerCase() === "fn") return { kind: "fn" };
  return { kind: "hotkey", accelerator: cfg.hotkey };
}

/** Human label for the effective trigger: "fn", "⌥ Space" (mac) or "Alt + Space" (elsewhere). */
export function triggerLabel(cfg: Pick<AppConfig, "triggerKey" | "hotkey">, mac = isMacPlatform()): string {
  const t = effectiveTrigger(cfg, mac);
  if (t.kind === "fn") return "fn";
  const parts = t.accelerator.split("+");
  if (mac) return parts.map((p) => KEY_GLYPH[p.toLowerCase()] ?? p).join(" ");
  return parts.map((p) => (p.toLowerCase() === "control" ? "Ctrl" : p)).join(" + ");
}

export async function getConfig(): Promise<AppConfig> {
  if (!inTauri) return structuredClone(CONFIG_DEFAULTS);
  const { invoke } = await import("@tauri-apps/api/core");
  return await invoke<AppConfig>("get_config");
}

export async function setConfig(config: AppConfig): Promise<void> {
  if (!inTauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("set_config", { config });
}

/** Subscribe to config changes broadcast by the Rust core. Returns an unlisten fn. */
export async function onConfigChanged(cb: (c: AppConfig) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return await listen<AppConfig>("config:changed", (e) => cb(e.payload));
}

export const isTauri = inTauri;
