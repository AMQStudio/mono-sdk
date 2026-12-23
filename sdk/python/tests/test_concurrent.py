from __future__ import annotations

import json
import os
import threading
import time

from monoharness_sdk import BodyAdapter

WORK = 0.3


class SlowBody:
    concurrent = True

    def __init__(self) -> None:
        self.runs = 0
        self.stopped = threading.Event()

    def discover(self, params: dict) -> dict:
        return {"body_id": "slow", "capabilities": [], "places": []}

    def execute(self, params: dict) -> dict:
        self.runs += 1
        self.stopped.wait(20 if params["action_id"] == "forever" else WORK)
        return {"accepted": True, "receipt": {"action_id": params["action_id"], "outcome": "done"}}

    def cancel(self, params: dict) -> dict:
        self.stopped.set()
        return {"cancelled": True}

    def resolve_approval(self, params: dict) -> dict:
        return {"applied": True}


def request(req_id: int, method: str, action: str) -> str:
    headers = {"idempotency_key": action, "protocol_version": {"major": 1, "minor": 0}}
    params = {"headers": headers, "action_id": action}
    return json.dumps({"jsonrpc": "2.0", "id": req_id, "method": method, "params": params}) + "\n"


def run(body: SlowBody, requests: list[str]) -> list[dict]:
    read_end, write_end = os.pipe()
    with os.fdopen(write_end, "w") as requests_in:
        requests_in.writelines(requests)
    out_read, out_write = os.pipe()
    with os.fdopen(read_end) as inp, os.fdopen(out_write, "w") as out:
        BodyAdapter(body).run_stdio(inp, out)
    with os.fdopen(out_read) as replies:
        return [json.loads(line) for line in replies]


def test_several_actions_run_at_once() -> None:
    start = time.monotonic()
    replies = run(SlowBody(), [request(n, "action/execute", f"act-{n}") for n in range(3)])
    assert sorted(r["id"] for r in replies) == [0, 1, 2]
    assert time.monotonic() - start < 2 * WORK


def test_cancel_is_answered_while_the_action_runs() -> None:
    replies = run(
        SlowBody(),
        [request(1, "action/execute", "forever"), request(2, "action/cancel", "forever")],
    )
    assert [r["id"] for r in replies] == [2, 1]


def test_a_repeated_request_runs_once_and_discovery_declares_concurrency() -> None:
    body = SlowBody()
    replies = run(
        body,
        [
            request(1, "action/execute", "act"),
            request(2, "action/execute", "act"),
            request(3, "body/discover", "d"),
        ],
    )
    assert body.runs == 1
    assert next(r for r in replies if r["id"] == 3)["result"]["_meta"]["concurrent"] is True
