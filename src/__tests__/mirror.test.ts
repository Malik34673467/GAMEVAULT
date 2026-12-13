import { describe, expect, it } from "vitest";
import { codecFromConfig } from "../lib/mirrorDecoder";

describe("codecFromConfig", () => {
  it("reads profile, constraints and level from the SPS", () => {
    // start code + SPS (0x67) baseline 0x42, constraints 0xc0, level 3.1 (0x1f), then PPS
    const cfg = new Uint8Array([0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x1f, 0xda, 0, 0, 0, 1, 0x68, 0xce, 0x3c, 0x80]);
    expect(codecFromConfig(cfg)).toBe("avc1.42c01f");
  });
  it("finds a high-profile SPS after a PPS", () => {
    const cfg = new Uint8Array([0, 0, 1, 0x68, 0xce, 0, 0, 1, 0x67, 0x64, 0x00, 0x28, 0xac]);
    expect(codecFromConfig(cfg)).toBe("avc1.640028");
  });
  it("returns null without an SPS", () => {
    expect(codecFromConfig(new Uint8Array([0, 0, 1, 0x65, 1, 2, 3]))).toBeNull();
  });
});
