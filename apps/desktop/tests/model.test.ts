import assert from "node:assert/strict";
import { test } from "node:test";
import { capabilityStatus, describeError, enabledCount } from "../ui/model.ts";
import { fixture, fixtureBridge } from "./fixture.ts";

test("unreported capabilities fail closed", () => {
  assert.equal(capabilityStatus(fixture(), "overlay").state, "unsupported");
  assert.equal(capabilityStatus(fixture(), "color-sampling").state, "permission-required");
});

test("preference count reflects enabled and disabled utility preferences", async () => {
  const bridge = fixtureBridge();
  assert.equal(enabledCount(await bridge.snapshot()), 0);
  assert.equal(enabledCount(await bridge.setUtility("color-picker", true)), 1);
  assert.equal(enabledCount(await bridge.setUtility("color-picker", false)), 0);
});

test("errors render stable messages without raw payloads", () => {
  assert.match(describeError("storage-unavailable"), /read-only/);
  assert.doesNotMatch(describeError("/private/file"), /private/);
});
