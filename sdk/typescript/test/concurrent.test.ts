import test from "node:test";
import assert from "node:assert/strict";
import { PassThrough } from "node:stream";
import { BodyAdapter, type BodyHandlers } from "../src/index.ts";

const WORK_MS = 300;

function request(id: number, method: string, action: string): string {
  const headers = { idempotency_key: action, protocol_version: { major: 1, minor: 0 } };
  return `${JSON.stringify({ jsonrpc: "2.0", id, method, params: { headers, action_id: action } })}\n`;
}

/** Sends `requests` to a slow body and returns the ids in reply order, and how often it worked. */
async function run(requests: string[]): Promise<{ replies: Record<string, any>[]; runs: number }> {
  let runs = 0;
  let stop = () => {};
  const stopped = new Promise<void>((resolve) => { stop = resolve; });
  const handlers = {
    concurrent: true,
    discover: () => ({ body_id: "slow", protocol_version: { major: 1, minor: 0 }, capabilities: [], places: [] }),
    execute: async (p: Record<string, unknown>) => {
      runs += 1;
      await (p.action_id === "forever" ? stopped : new Promise((resolve) => setTimeout(resolve, WORK_MS)));
      return { accepted: true };
    },
    cancel: () => { stop(); return { cancelled: true }; },
    resolveApproval: () => ({ applied: true }),
  } as BodyHandlers;
  const input = new PassThrough();
  const output = new PassThrough();
  input.end(requests.join(""));
  await new BodyAdapter(handlers).runStdio(input, output);
  const text = String(output.read());
  return { replies: text.trim().split("\n").map((line) => JSON.parse(line)), runs };
}

test("several actions run at once", async () => {
  const start = performance.now();
  const { replies } = await run([1, 2, 3].map((n) => request(n, "action/execute", `act-${n}`)));
  assert.equal(replies.length, 3);
  assert.ok(performance.now() - start < 2 * WORK_MS);
});

test("cancel is answered while the action runs", async () => {
  const { replies } = await run([request(1, "action/execute", "forever"), request(2, "action/cancel", "forever")]);
  assert.deepEqual(replies.map((r) => r.id), [2, 1]);
});

test("a repeated request runs once and discovery declares concurrency", async () => {
  const { replies, runs } = await run([
    request(1, "action/execute", "act"), request(2, "action/execute", "act"), request(3, "body/discover", "d"),
  ]);
  assert.equal(runs, 1);
  assert.equal(replies.find((r) => r.id === 3)?.result._meta.concurrent, true);
});
