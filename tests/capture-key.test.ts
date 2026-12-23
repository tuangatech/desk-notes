import { describe, expect, it } from "vitest";

import {
  type KeyPress,
  captureShortcut,
  captureTitle,
  isCaptureKey,
  isRecordKey,
  recordShortcut,
  recordTitle,
} from "../src/capture-key";

const press = (over: Partial<KeyPress>): KeyPress => ({
  code: "KeyS",
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  repeat: false,
  isComposing: false,
  ...over,
});

describe("the capture key", () => {
  it("is Cmd+Ctrl+S on a Mac", () => {
    expect(isCaptureKey(press({ metaKey: true, ctrlKey: true }), true)).toBe(true);
  });

  it("is Ctrl+Shift+S on Windows", () => {
    expect(isCaptureKey(press({ ctrlKey: true, shiftKey: true }), false)).toBe(true);
  });

  it("is not the other system's keys", () => {
    expect(isCaptureKey(press({ ctrlKey: true, shiftKey: true }), true)).toBe(false);
    expect(isCaptureKey(press({ metaKey: true, ctrlKey: true }), false)).toBe(false);
  });

  it("is not a key with a modifier too many or too few", () => {
    expect(isCaptureKey(press({ metaKey: true }), true)).toBe(false);
    expect(isCaptureKey(press({ ctrlKey: true }), true)).toBe(false);
    expect(isCaptureKey(press({ metaKey: true, ctrlKey: true, shiftKey: true }), true)).toBe(false);
    expect(isCaptureKey(press({ metaKey: true, ctrlKey: true, altKey: true }), true)).toBe(false);
    expect(isCaptureKey(press({ ctrlKey: true }), false)).toBe(false);
    expect(isCaptureKey(press({ ctrlKey: true, shiftKey: true, altKey: true }), false)).toBe(false);
    expect(isCaptureKey(press({ ctrlKey: true, shiftKey: true, metaKey: true }), false)).toBe(false);
  });

  it("is not another letter, a held key or a key of an input method", () => {
    expect(isCaptureKey(press({ metaKey: true, ctrlKey: true, code: "KeyC" }), true)).toBe(false);
    expect(isCaptureKey(press({ metaKey: true, ctrlKey: true, repeat: true }), true)).toBe(false);
    expect(isCaptureKey(press({ metaKey: true, ctrlKey: true, isComposing: true }), true)).toBe(false);
  });

  it("is written the way the platform writes it", () => {
    expect(captureShortcut(true)).toBe("⌃⌘S");
    expect(captureShortcut(false)).toBe("Ctrl+Shift+S");
    expect(captureTitle(true)).toBe("Capture the screen (⌃⌘S)");
  });
});

describe("the record key", () => {
  it("is Cmd+Ctrl+R on a Mac and Ctrl+Shift+R on Windows", () => {
    expect(isRecordKey(press({ code: "KeyR", metaKey: true, ctrlKey: true }), true)).toBe(true);
    expect(isRecordKey(press({ code: "KeyR", ctrlKey: true, shiftKey: true }), false)).toBe(true);
  });

  it("is not the other system's keys, another letter, a held key or the capture key", () => {
    expect(isRecordKey(press({ code: "KeyR", ctrlKey: true, shiftKey: true }), true)).toBe(false);
    expect(isRecordKey(press({ code: "KeyR", metaKey: true, ctrlKey: true }), false)).toBe(false);
    expect(isRecordKey(press({ code: "KeyR", metaKey: true }), true)).toBe(false);
    expect(isRecordKey(press({ code: "KeyR", metaKey: true, ctrlKey: true, repeat: true }), true)).toBe(false);
    expect(isRecordKey(press({ metaKey: true, ctrlKey: true }), true)).toBe(false);
    expect(isCaptureKey(press({ code: "KeyR", metaKey: true, ctrlKey: true }), true)).toBe(false);
  });

  it("is written the way the platform writes it", () => {
    expect(recordShortcut(true)).toBe("⌃⌘R");
    expect(recordShortcut(false)).toBe("Ctrl+Shift+R");
    expect(recordTitle(false)).toBe("Record the screen (Ctrl+Shift+R)");
  });
});
