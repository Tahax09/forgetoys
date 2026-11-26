// SPDX-License-Identifier: MIT
// Appends every failed or flaky test result to test-failures.jsonl (git-ignored) so evidence
// survives later runs, which clear test-results/. Records the error message and system load.
import { appendFileSync, mkdirSync } from "node:fs";
import { loadavg } from "node:os";
import type { Reporter, TestCase, TestResult } from "@playwright/test/reporter";

export default class FailureLog implements Reporter {
  onTestEnd(test: TestCase, result: TestResult) {
    if (result.status === "passed" || result.status === "skipped") return;
    mkdirSync("test-failure-log", { recursive: true });
    const entry = {
      at: new Date().toISOString(),
      project: test.parent.project()?.name,
      title: test.titlePath().slice(1).join(" › "),
      status: result.status,
      retry: result.retry,
      durationMs: result.duration,
      load: loadavg().map((v) => Math.round(v * 10) / 10),
      error: (result.error?.message ?? "").slice(0, 2000),
      trace: result.attachments.find((a) => a.name === "trace")?.path,
    };
    appendFileSync("test-failure-log/failures.jsonl", `${JSON.stringify(entry)}\n`);
  }
}
