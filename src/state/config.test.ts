import { describe, it, expect, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { CONFIG_DEFAULTS, getConfig, effectiveTrigger, triggerLabel } from "./config";

describe("CONFIG_DEFAULTS", () => {
  it("has the expected first-run shape", () => {
    expect(CONFIG_DEFAULTS.userName).toBe("");
    expect(CONFIG_DEFAULTS.onboarded).toBe(false);
    expect(CONFIG_DEFAULTS.model).toBe("base");
    expect(CONFIG_DEFAULTS.transcribe.enabled).toBe(false);
    expect(CONFIG_DEFAULTS.theme.dark).toBe(false);
  });
});

describe("getConfig", () => {
  it("returns the backend config via invoke('get_config')", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ ...CONFIG_DEFAULTS, userName: "Ada", onboarded: true });
    const c = await getConfig();
    expect(invoke).toHaveBeenCalledWith("get_config");
    expect(c.userName).toBe("Ada");
    expect(c.onboarded).toBe(true);
  });
});

describe("effectiveTrigger", () => {
  it("is fn on macOS with triggerKey Fn", () => {
    expect(effectiveTrigger({ triggerKey: "Fn", hotkey: "Alt+Space" }, true)).toEqual({ kind: "fn" });
  });
  it("matches triggerKey Fn case-insensitively", () => {
    expect(effectiveTrigger({ triggerKey: "fn" as never, hotkey: "Alt+Space" }, true)).toEqual({ kind: "fn" });
  });
  it("is the hotkey on macOS with triggerKey Hotkey", () => {
    expect(effectiveTrigger({ triggerKey: "Hotkey", hotkey: "Alt+Space" }, true)).toEqual({
      kind: "hotkey",
      accelerator: "Alt+Space",
    });
  });
  it("falls back to the hotkey off macOS even when triggerKey is Fn", () => {
    expect(effectiveTrigger({ triggerKey: "Fn", hotkey: "Alt+Space" }, false)).toEqual({
      kind: "hotkey",
      accelerator: "Alt+Space",
    });
  });
  it("detects the platform from a user agent by default", () => {
    const spy = vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)");
    try {
      expect(effectiveTrigger(CONFIG_DEFAULTS)).toEqual({ kind: "fn" });
    } finally {
      spy.mockRestore();
    }
  });
});

describe("triggerLabel", () => {
  it("is 'fn' on macOS with the default config", () => {
    expect(triggerLabel(CONFIG_DEFAULTS, true)).toBe("fn");
  });
  it("renders glyphs on macOS for a hotkey trigger", () => {
    expect(triggerLabel({ triggerKey: "Hotkey", hotkey: "Alt+Space" }, true)).toBe("⌥ Space");
  });
  it("renders words off macOS, ignoring triggerKey Fn", () => {
    expect(triggerLabel({ triggerKey: "Fn", hotkey: "Alt+Space" }, false)).toBe("Alt + Space");
  });
  it("handles a custom accelerator on both platforms", () => {
    const cfg = { triggerKey: "Hotkey", hotkey: "Control+Shift+D" } as const;
    expect(triggerLabel(cfg, true)).toBe("⌃ ⇧ D");
    expect(triggerLabel(cfg, false)).toBe("Ctrl + Shift + D");
  });
});
