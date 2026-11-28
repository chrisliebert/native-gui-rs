# Job Runner Dashboard — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_job_runner`](../../apps/native-gui-examples/examples/gui_job_runner.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_job_runner`.

**Sample data.** 6 configured developer jobs in all lifecycle states: cargo check (succeeded), cargo test (running), clippy lint (failed with stderr traces), code format (cancelled), doc build (pending), and backlog check (succeeded).

## Actions

- [Build dashboard overview](#overview) — *Launch*
- [Inspect succeeded build logs](#select-succeeded) — *Configured Jobs › Select cargo-check*
- [Inspect lint failure stderr](#select-failed) — *Configured Jobs › Select clippy-lint*
- [Define a new build job](#add-job) — *New › enter job details › Add Job*
- [Edit a configured job](#edit-job) — *Select a job › edit its fields › Save Changes*
- [Increase concurrency limit](#inc-concurrency) — *Toolbar › [+]*
- [Decrease concurrency limit](#dec-concurrency) — *Toolbar › [-]*
- [Copy the selected job log](#copy-job-log) — *Copy selected log*
- [Guard rerun while busy](#rerun-job-guard) — *Rerun last job*
- [Clear all job states](#clear-jobs) — *Toolbar › Clear / Reset*
- [Stop running jobs](#stop-jobs) — *Toolbar › Stop All*
- [Run all pending jobs](#run-jobs) — *Toolbar › Run All*

<a id="overview"></a>

## Build dashboard overview

**Trigger:** Launch · **Step id:** `overview`

Dashboard layout with summary stats, job queue pills, and streaming log tail for the compilation job.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/overview.png"><img src="../screenshots/windows/showcase/gui_job_runner/overview.png" width="480" alt="Job Runner Dashboard: Build dashboard overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/overview.png"><img src="../screenshots/macos/showcase/gui_job_runner/overview.png" width="480" alt="Job Runner Dashboard: Build dashboard overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/overview.png"><img src="../screenshots/linux/showcase/gui_job_runner/overview.png" width="480" alt="Job Runner Dashboard: Build dashboard overview (Linux)"></a> |

<a id="select-succeeded"></a>

## Inspect succeeded build logs

**Trigger:** Configured Jobs › Select cargo-check · **Step id:** `select-succeeded`

Inspects output lines and timings from the completed compilation job.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/select-succeeded.png"><img src="../screenshots/windows/showcase/gui_job_runner/select-succeeded.png" width="480" alt="Job Runner Dashboard: Inspect succeeded build logs (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/select-succeeded.png"><img src="../screenshots/macos/showcase/gui_job_runner/select-succeeded.png" width="480" alt="Job Runner Dashboard: Inspect succeeded build logs (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/select-succeeded.png"><img src="../screenshots/linux/showcase/gui_job_runner/select-succeeded.png" width="480" alt="Job Runner Dashboard: Inspect succeeded build logs (Linux)"></a> |

<a id="select-failed"></a>

## Inspect lint failure stderr

**Trigger:** Configured Jobs › Select clippy-lint · **Step id:** `select-failed`

Views compiler error diagnostics and status pill for the failed job.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/select-failed.png"><img src="../screenshots/windows/showcase/gui_job_runner/select-failed.png" width="480" alt="Job Runner Dashboard: Inspect lint failure stderr (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/select-failed.png"><img src="../screenshots/macos/showcase/gui_job_runner/select-failed.png" width="480" alt="Job Runner Dashboard: Inspect lint failure stderr (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/select-failed.png"><img src="../screenshots/linux/showcase/gui_job_runner/select-failed.png" width="480" alt="Job Runner Dashboard: Inspect lint failure stderr (Linux)"></a> |

<a id="add-job"></a>

## Define a new build job

**Trigger:** New › enter job details › Add Job · **Step id:** `add-job`

Adds a configured command with space-separated arguments to the in-memory queue.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/add-job.png"><img src="../screenshots/windows/showcase/gui_job_runner/add-job.png" width="480" alt="Job Runner Dashboard: Define a new build job (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/add-job.png"><img src="../screenshots/macos/showcase/gui_job_runner/add-job.png" width="480" alt="Job Runner Dashboard: Define a new build job (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/add-job.png"><img src="../screenshots/linux/showcase/gui_job_runner/add-job.png" width="480" alt="Job Runner Dashboard: Define a new build job (Linux)"></a> |

<a id="edit-job"></a>

## Edit a configured job

**Trigger:** Select a job › edit its fields › Save Changes · **Step id:** `edit-job`

Updates a stopped job's name, executable, and arguments, resetting its old status and log.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/edit-job.png"><img src="../screenshots/windows/showcase/gui_job_runner/edit-job.png" width="480" alt="Job Runner Dashboard: Edit a configured job (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/edit-job.png"><img src="../screenshots/macos/showcase/gui_job_runner/edit-job.png" width="480" alt="Job Runner Dashboard: Edit a configured job (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/edit-job.png"><img src="../screenshots/linux/showcase/gui_job_runner/edit-job.png" width="480" alt="Job Runner Dashboard: Edit a configured job (Linux)"></a> |

<a id="inc-concurrency"></a>

## Increase concurrency limit

**Trigger:** Toolbar › [+] · **Step id:** `inc-concurrency`

Increments the parallel execution limit from 2 to 3 workers.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/inc-concurrency.png"><img src="../screenshots/windows/showcase/gui_job_runner/inc-concurrency.png" width="480" alt="Job Runner Dashboard: Increase concurrency limit (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/inc-concurrency.png"><img src="../screenshots/macos/showcase/gui_job_runner/inc-concurrency.png" width="480" alt="Job Runner Dashboard: Increase concurrency limit (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/inc-concurrency.png"><img src="../screenshots/linux/showcase/gui_job_runner/inc-concurrency.png" width="480" alt="Job Runner Dashboard: Increase concurrency limit (Linux)"></a> |

<a id="dec-concurrency"></a>

## Decrease concurrency limit

**Trigger:** Toolbar › [-] · **Step id:** `dec-concurrency`

Decrements the parallel execution limit to 1 worker.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/dec-concurrency.png"><img src="../screenshots/windows/showcase/gui_job_runner/dec-concurrency.png" width="480" alt="Job Runner Dashboard: Decrease concurrency limit (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/dec-concurrency.png"><img src="../screenshots/macos/showcase/gui_job_runner/dec-concurrency.png" width="480" alt="Job Runner Dashboard: Decrease concurrency limit (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/dec-concurrency.png"><img src="../screenshots/linux/showcase/gui_job_runner/dec-concurrency.png" width="480" alt="Job Runner Dashboard: Decrease concurrency limit (Linux)"></a> |

<a id="copy-job-log"></a>

## Copy the selected job log

**Trigger:** Copy selected log · **Step id:** `copy-job-log`

Copies stdout and stderr for the selected job.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/copy-job-log.png"><img src="../screenshots/windows/showcase/gui_job_runner/copy-job-log.png" width="480" alt="Job Runner Dashboard: Copy the selected job log (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/copy-job-log.png"><img src="../screenshots/macos/showcase/gui_job_runner/copy-job-log.png" width="480" alt="Job Runner Dashboard: Copy the selected job log (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/copy-job-log.png"><img src="../screenshots/linux/showcase/gui_job_runner/copy-job-log.png" width="480" alt="Job Runner Dashboard: Copy the selected job log (Linux)"></a> |

<a id="rerun-job-guard"></a>

## Guard rerun while busy

**Trigger:** Rerun last job · **Step id:** `rerun-job-guard`

Refuses a rerun until active and queued jobs have finished.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/rerun-job-guard.png"><img src="../screenshots/windows/showcase/gui_job_runner/rerun-job-guard.png" width="480" alt="Job Runner Dashboard: Guard rerun while busy (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/rerun-job-guard.png"><img src="../screenshots/macos/showcase/gui_job_runner/rerun-job-guard.png" width="480" alt="Job Runner Dashboard: Guard rerun while busy (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/rerun-job-guard.png"><img src="../screenshots/linux/showcase/gui_job_runner/rerun-job-guard.png" width="480" alt="Job Runner Dashboard: Guard rerun while busy (Linux)"></a> |

<a id="clear-jobs"></a>

## Clear all job states

**Trigger:** Toolbar › Clear / Reset · **Step id:** `clear-jobs`

Resets all jobs to Pending state and clears log buffers.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/clear-jobs.png"><img src="../screenshots/windows/showcase/gui_job_runner/clear-jobs.png" width="480" alt="Job Runner Dashboard: Clear all job states (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/clear-jobs.png"><img src="../screenshots/macos/showcase/gui_job_runner/clear-jobs.png" width="480" alt="Job Runner Dashboard: Clear all job states (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/clear-jobs.png"><img src="../screenshots/linux/showcase/gui_job_runner/clear-jobs.png" width="480" alt="Job Runner Dashboard: Clear all job states (Linux)"></a> |

<a id="stop-jobs"></a>

## Stop running jobs

**Trigger:** Toolbar › Stop All · **Step id:** `stop-jobs`

Signals all in-flight workers to abort immediately.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/stop-jobs.png"><img src="../screenshots/windows/showcase/gui_job_runner/stop-jobs.png" width="480" alt="Job Runner Dashboard: Stop running jobs (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/stop-jobs.png"><img src="../screenshots/macos/showcase/gui_job_runner/stop-jobs.png" width="480" alt="Job Runner Dashboard: Stop running jobs (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/stop-jobs.png"><img src="../screenshots/linux/showcase/gui_job_runner/stop-jobs.png" width="480" alt="Job Runner Dashboard: Stop running jobs (Linux)"></a> |

<a id="run-jobs"></a>

## Run all pending jobs

**Trigger:** Toolbar › Run All · **Step id:** `run-jobs`

Schedules pending tasks up to the concurrency ceiling.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_job_runner/run-jobs.png"><img src="../screenshots/windows/showcase/gui_job_runner/run-jobs.png" width="480" alt="Job Runner Dashboard: Run all pending jobs (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_job_runner/run-jobs.png"><img src="../screenshots/macos/showcase/gui_job_runner/run-jobs.png" width="480" alt="Job Runner Dashboard: Run all pending jobs (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_job_runner/run-jobs.png"><img src="../screenshots/linux/showcase/gui_job_runner/run-jobs.png" width="480" alt="Job Runner Dashboard: Run all pending jobs (Linux)"></a> |
