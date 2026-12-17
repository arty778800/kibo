// v0.9.5.3: checks for the stacked approval card rules. Run: node --test src/approvalStack.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { APPROVAL_TIMEOUT_MS, pendingLabel, secondsLeft, soonestLeft, stackView, withoutExpired } from "./approvalStack.ts";

test("timeout is 30 seconds", () => {
  assert.equal(APPROVAL_TIMEOUT_MS, 30_000);
});

test("collapse at two or more, expand toggles", () => {
  assert.equal(stackView(0, false), "none");
  assert.equal(stackView(1, false), "single");
  assert.equal(stackView(1, true), "single");
  assert.equal(stackView(3, false), "collapsed");
  assert.equal(stackView(3, true), "expanded");
});

test("countdown counts down from 30 and stops at 0", () => {
  assert.equal(secondsLeft(1000, 1000), 30);
  assert.equal(secondsLeft(1000, 10_500), 21);
  assert.equal(secondsLeft(1000, 31_000), 0);
  assert.equal(secondsLeft(1000, 90_000), 0);
  assert.equal(soonestLeft([5000, 1000, 9000], 11_000), 20);
});

test("timed-out cards are dropped", () => {
  const asks = [{ key: 1, askedAt: 0 }, { key: 2, askedAt: 20_000 }];
  assert.deepEqual(withoutExpired(asks, 29_999).map((a) => a.key), [1, 2]);
  assert.deepEqual(withoutExpired(asks, 30_000).map((a) => a.key), [2]);
  assert.deepEqual(withoutExpired(asks, 50_000), []);
});

test("pending label", () => {
  assert.equal(pendingLabel(3), "3 pending approvals");
  assert.equal(pendingLabel(1), "1 pending approval");
});
