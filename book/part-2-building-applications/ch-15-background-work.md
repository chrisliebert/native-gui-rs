# Chapter 15 — Background Work and Async UI

![Chapter 15 Illustration](../media/ch15-1792461565022-733f0247.jpg)

> **What the Lanterns Refused to Reveal**  
> *By the still waters of a nocturnal lake, a woman watches glowing sky lanterns drift silently into the heavens, each carrying an ethereal silhouette toward distant shores. Her fingers clutch an open pocket watch inscribed "XV - NOT YET" upon a stone pavilion—waiting patiently for the distant signals to return before she can take the next step.*
>
> **The Engineering Reality**  
> Slow work — copying files, reading a big log, calling a server — must never freeze the window. The floating lanterns are that work, drifting off on worker threads; the woman with her watch is the UI thread, free to answer the user while she waits for each lantern's message to come back. This chapter covers the one handle workers use to send those messages (`UiProxy`), what it promises, and the patterns that keep progress bars honest and saves safe.

A desktop application that freezes is a desktop application users distrust. The rule
is absolute: **never block the UI thread.** The library makes that rule livable with
one carefully bounded mechanism — `UiProxy` — plus task lifecycle events that let
your UI stay accurate about what workers are doing. This chapter covers the command
queue's exact guarantees, the patterns for progress and results, and the design
philosophy that keeps the shared model free of an async runtime.

**In this chapter:**

- The one-rule model: workers post commands, the UI thread applies them.
- `UiProxy`: `Send`, bounded, FIFO, and what happens when things go wrong.
- `TaskCommand` and `TaskEvent`: the widget mutations and lifecycle notifications.
- The wake hook: how a blocked `wait_event` learns there is work.
- Patterns: progress reporting, cancellation by proxy lifetime, debounced saves.
- Why there is deliberately no async runtime in the library.

## The model in one paragraph

```mermaid
sequenceDiagram
  participant Worker
  participant Proxy as UiProxy
  participant Queue as Bounded queue
  participant UI as UI thread
  Worker->>Proxy: post TaskCommand
  Proxy->>Queue: enqueue or return TaskSendError
  Queue-->>UI: wake event loop
  UI->>Queue: drain in FIFO order
  UI->>UI: apply setter and emit TaskEvent
```

*Figure 15.1: Background workers communicate only through the bounded `UiProxy` queue; widget mutation remains on the UI thread.*

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Background task progress on Windows Win32](../../docs/screenshots/windows/widgets/gui_background_tasks.png)](../../docs/screenshots/windows/widgets/gui_background_tasks.png)<br><sub>Win32 Native</sub> | [![Background task progress on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_background_tasks.png)](../../docs/screenshots/macos/widgets/gui_background_tasks.png)<br><sub>Cocoa AppKit</sub> | [![Background task progress on Linux GTK4](../../docs/screenshots/linux/widgets/gui_background_tasks.png)](../../docs/screenshots/linux/widgets/gui_background_tasks.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 15.2: Background task demonstration window in idle launch state prior to starting worker tasks, with inactive progress indicators across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_background_tasks).*

Background threads never touch `Ui`, never borrow widgets, never hold a `Signal`.
They hold a cloneable, `Send` handle — `UiProxy` — and post `TaskCommand` values
into a **bounded channel**. The UI thread drains that channel inside its event
functions (`wait_event`, `poll_event`, `dispatch_events`, `run_until_closed`) and
applies every mutation through the same setter paths a direct call would use. Task
lifecycle notifications (`Progress`, `Finished`, `Failed`) come back to the UI thread
as `UiEvent::Task` values. That is the entire concurrency story — no runtime, no
executor, no `Send` widget handles.

```rust
use native_gui::prelude::*;

let label = ui.create(WidgetKind::Label, Some("idle"))?;
let proxy = ui.task_proxy();                       // Send handle for workers

let token = proxy.start_task();                    // TaskToken for TaskId(1)
let worker_proxy = proxy.clone();
std::thread::spawn(move || {
    // ... the slow work ...
    let _ = worker_proxy.set_text(label, "done");
    let _ = worker_proxy.finish(&token);
});

while let Ok(event) = ui.wait_event() {            // queue applies while waiting
    if matches!(event, UiEvent::Task(_)) { break; }
}
assert_eq!(ui.widget(label).and_then(|s| s.text.as_deref()), Some("done"));
```

The listing is the module's own doc example, and it demonstrates the whole
contract: post from the worker, drain on the UI thread, observe the lifecycle event.

## `UiProxy` guarantees

Five guarantees are documented and tested; each one is a decision you can rely on:

1. **FIFO.** Commands are applied in post order. Progress updates cannot arrive
   out of order.
2. **Bounded.** The queue capacity is `DEFAULT_TASK_QUEUE_CAPACITY` (256). A runaway
   worker gets `TaskSendError::Full` — it can back off or drop intermediate progress —
   instead of growing memory without limit or blocking the UI thread.
3. **Closed means stop.** Once the owning `Ui` is dropped, posts fail with
   `TaskSendError::Closed`, so stale workers terminate deterministically instead of
   posting into the void. Commands still queued at that moment are discarded. Call
   `ui.shutdown()` (it consumes the `Ui`) after the final `drain_task_commands` to get
   the number of discarded commands, so a lost worker commit is never silent (B-688).
4. **Removed widgets are rejected, not panicked.** A command targeting a removed
   widget is counted in the drain report's `rejected` field; it never panics.
5. **Widget commands are exactly `set_*`.** `SetText`, `SetValue`, `SetChecked`,
   `SetEnabled`, `SetVisible`, plus the collection replacements `SetDataListItems`
   and `SetDataGridRows`, mutate a widget through the same code path as the direct
   call — same guards, same backend forwarding. A command that cannot apply (its
   widget was removed, or the widget refused) also comes back to the UI thread as a
   `TaskEvent::Aborted { widget_id, command, reason }`, one per command, so a worker
   whose final result was lost does not fail silently.

The first design lesson follows directly from guarantees 2 and 3: **treat posting
as fallible.** Every posting method returns `Result<(), TaskSendError>`, and the
`let _ =` in examples is a deliberate choice for demo brevity, not a recommendation.
Production workers should decide: drop intermediate progress under pressure, retry,
or fail the task.

## Lifecycle: `TaskId`, `TaskEvent`

Progress and completion travel separately from mutation commands, because the UI
thread should be able to *react* to worker state, not just receive its effects:

```rust
let token = proxy.start_task();          // returns a TaskToken (id + cancel flag)
proxy.progress(&token, 42.0)?;           // → UiEvent::Task(TaskEvent::Progress { .. })
proxy.finish(&token)?;                   // → UiEvent::Task(TaskEvent::Finished { .. })
proxy.fail(&token, "disk full")?;        // → UiEvent::Task(TaskEvent::Failed { .. })
```

On the UI thread:

```rust
UiEvent::Task(TaskEvent::Progress { task, value }) => { /* progress bar */ }
UiEvent::Task(TaskEvent::Finished { task })           => { /* clear busy state */ }
UiEvent::Task(TaskEvent::Failed { task, message })    => { /* show status */ }
```

Design notes from the source that shape how you use it:

- **`TaskId`s are allocated by the proxy** (unique per proxy, starting at 1) and are
  stable for the operation's lifetime. `start_task` wraps the id in a `TaskToken`;
  `token.id()` reads it, and storing the id with task state is the supported
  pattern.
- **`Finished` means "the worker says it is done"** — completed or cancelled is an
  application distinction ("the app decides which," says the docs). Your core
  tracks the difference; the library does not guess.
- **Duplicate `Finished` posts are delivered as-is** so the UI layer decides how
  strict to be. Idempotent UI state (clearing a busy flag twice) is trivially safe;
  counters are not — design accordingly.

## The wake hook

A blocking `wait_event` parks the thread inside the platform's event system
(`GetMessageW` on Win32, main-context iteration on GTK, the main run loop on
Cocoa). If a worker posts a command
while the UI thread sleeps, something must interrupt it. That something is the
**wake hook**:

- `Backend::wake_handle()` returns an optional `Arc<dyn Fn() + Send + Sync>` — a
  thread-safe nudge into the backend's loop (Win32 posts `WM_TASK_WAKE` via
  `PostThreadMessageW`; GTK wakes the main context; Cocoa sets a flag and calls
  `CFRunLoopWakeUp` on the main run loop; Mock uses a condvar, `B-149`).
- `Ui::task_proxy` embeds the hook into every `UiProxy`, so a post promptly
  interrupts a blocked `wait_event`.
- The wake travels as an internal `UiEvent::TasksPending` marker that `Ui` **consumes
  while draining and never returns to application code** (Chapter 9's catalog marks
  it internal for exactly this reason).
- Lanes without a hook return `None`; queued commands then apply at the next organic
  event. That is a degradation, not a failure — but it is why "the UI feels lazy
  under a burst of posts" can be a lane capability question rather than a bug in
  your worker.

## Patterns

### Progress: report sparingly, drain promptly

Progress events are UI-visible; each one costs an event and a repaint. The bounded
queue is your ally: post progress only when the percentage changed by a step you
care about (1%, 5%), and let `Full` be your signal to drop intermediate updates.
The file manager's copy/paste flow does exactly this — a progress callback updates a
`ProgressBar` on a coarse cadence while the copy continues (Chapter 29).

### Backpressure taxonomy: lossy telemetry versus lossless lifecycle

The bounded channel (`DEFAULT_TASK_QUEUE_CAPACITY = 256`) guarantees that runaway
workers cannot exhaust host memory. However, queue saturation surfaces a crucial
architectural distinction between two categories of background messages:

1. **Lossy telemetry (progress updates, streaming metrics, high-frequency polls):**
   When `proxy.progress(...)` returns `Err(TaskSendError::Full)`, dropping the update
   is the correct behavior. The UI thread is already saturated with repaints; dropping
   intermediate progress frames sheds load gracefully.
2. **Lossless lifecycle (task completion, failure tokens, transactional commits):**
   `TaskEvent::Finished`, `TaskEvent::Failed`, and transactional data results **must
   never be dropped**. If a worker drops `Finished` on `TaskSendError::Full`, the UI
   thread will stay in its busy state forever. The proxy has a built-in path for
   these: `finish_lossless(&token, timeout)`, `fail_lossless(&token, message,
   timeout)`, and the general `send_lossless(command, timeout)` keep retrying until
   the queue has room or the timeout runs out. Only then do they return `Full`, and
   at that point you know for certain the command was not queued.

### Cancellation by proxy lifetime, plus a flag

The library gives you two cooperative cancellation tools and no preemption:

- **Lifetime.** Dropping `Ui` closes the channel; the next post returns `Closed`, and
  a well-written worker checks and stops. This covers shutdown.
- **Flags.** For user-initiated cancel, keep a clone of the `TaskToken` on the UI
  thread and call `token.cancel()`; the worker checks `token.is_cancelled()`
  between work units. (A shared `Arc<AtomicBool>` is the same idea by hand.) The
  search flow in the file manager uses exactly this shape: the walk checks a cancel
  flag and reports partial results.

There is deliberately no API that kills a running task. Killing a thread mid-write is how data
corruption happens; asking a worker to stop between units is how robust applications
are written.

### Debounced saves off the UI thread

The todo board's persistence (Chapter 16) threads this needle precisely: on data
change, start a 500 ms idle timer; when it fires, hand the serialized document to a
background thread that writes atomically; failures surface in the status line. The
worker never touches widgets — it receives *bytes and a path* — and the UI thread
never blocks on the filesystem. Copy this pattern for any autosave.

### Long computations, short UI updates

The most common mis-split is "do everything on the worker, including formatting."
Formatting is cheap; move it to the UI thread. Workers should send *values* (counts,
rows, percentages), not pre-rendered strings — strings made off-thread cannot adapt
to a locale or theme change, and they bloat the queue.

### Streaming from external processes

The process-monitor pair (`gui_process_monitor` / `mock_process_monitor`) extends the
seam to a child process: a worker spawns `std::process::Command`, pumps stdout and
stderr on dedicated reader threads into one channel, and posts tagged lines — the
worker owns all process and pipe access, and the UI thread only applies queue
commands. Two details generalize. First, the spawn itself sits behind a
`ProcessSource` trait, so the headless twin (and CI) replays a scripted double
instead of depending on a shell: fake the boundary, not the pipe. Second,
cancellation polls the token every 50 ms while output is quiet, then kills and reaps
the child — remote work needs a boundary the flag can interrupt, not just a flag.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Process monitor on Windows Win32](../../docs/screenshots/windows/widgets/gui_process_monitor.png)](../../docs/screenshots/windows/widgets/gui_process_monitor.png)<br><sub>Win32 Native</sub> | [![Process monitor on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_process_monitor.png)](../../docs/screenshots/macos/widgets/gui_process_monitor.png)<br><sub>Cocoa AppKit</sub> | [![Process monitor on Linux GTK4](../../docs/screenshots/linux/widgets/gui_process_monitor.png)](../../docs/screenshots/linux/widgets/gui_process_monitor.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 15.3: Process monitor interface comparison (gui_process_monitor); Windows and Cocoa captures show execution logs after process completion, whereas GTK displays the quiescent initial state before process execution.*

### Define and edit queued commands

The Job Runner & Build Dashboard example makes the process queue configurable:
select a job to edit its name, executable, and space-separated arguments, or clear
the editor and add another job. Saving a stopped job resets its previous status and
log; configuration changes are disabled while workers are active so a late output
message cannot be attributed to a new command. Arguments are passed directly to
`std::process::Command` without a shell, so shell quoting and expansions are not
interpreted. The six seeded showcase jobs use scripted output, while jobs you add or
edit run the configured executable when you choose **Run All**. Definitions remain
in memory for the lifetime of this example; it does not save them across launches.
The shared model, editor, and Mock interaction test live in
`apps/native-gui-examples/examples/common/job_runner.rs`,
`apps/native-gui-examples/examples/common/showcase_data_apps.rs`, and
`apps/native-gui-examples/tests/showcase_data_tours.rs`.

### Streaming from the filesystem

The folder-watcher pair (`gui_folder_watcher` / `mock_folder_watcher`) adds the
bursty case: change notifications arrive in storms (editors write temp files, saves
touch metadata twice), so the worker folds repeats per path into one live row before
it posts. The debouncer is shared core code, not shell code, which is what makes the
headless twin deterministic — it replays a `ScriptedSource` and asserts the folded
rows, the pause counter, and the stale rejection after teardown. Two contracts are
worth copying. *Pause is a drop policy, not a queue*: paused events are counted and
discarded so resuming cannot replay a stale burst. *Teardown rejects late events*:
`stop()` flips the debouncer to a state where `observe` returns `Stale`, mirroring
the proxy's closed-means-stop rule. The change source is deliberately std-only
(snapshot diffing on a poll interval), so the example needs no watcher crate; swap in
a platform watcher behind the same `WatcherSource` trait when you want immediacy.

## Bounded log-viewer foundation

The B-712 foundation in `apps/native-gui-examples/examples/common/log_viewer/` tests bounded entry
storage and worker queues, explicit drop counts, partial UTF-8 lines,
generation rejection, pause/resume and cancellation with real temporary
files. The `gui_log_viewer` shell opens and tails a selected file, filters by
severity or literal text, and lets you inspect and copy a selected multiline
entry. Its controls use stock-art roles for opening, pause/resume, severity,
and copy actions; informational, warning, and error rows use blue, yellow, and
red severity markers respectively. Clicking a row selects its full multiline detail.
`apps/native-gui-examples/tests/log_viewer.rs` includes a 10,000-entry burst,
Mock selection and clipboard workflows, and shell checks for icon roles,
severity colors, pause/resume state, and row selection. The native-host
interaction acceptance is tracked separately from these Mock contracts;
bounded core tests alone do not establish native latency.

## Why there is no async runtime

The library could have shipped a `tokio`-flavored executor and a `Future`-based
widget API. It deliberately does not, and knowing why will save you from fighting
the design:

- **The platform loops are blocking.** Win32's `GetMessageW` and GTK's main context
  are the event sources; they are not `Future`s and cannot be made one without a
  wrapper runtime.
- **The shared model stays dependency-light.** The default build does not include
  Serde; the core's layout engine is an owned, zero-dependency pure Rust implementation. A runtime would ride into every
  build.
- **Threads plus a bounded queue are enough.** The guarantees above (FIFO, bounded,
  closed-means-stop) cover the entire UI-worker interaction surface. Applications
  that want async can compose their own runtime *above* the proxy — spawn tasks in
  `tokio`, and post results via `UiProxy` — without the library imposing one.

> **Honesty.** The wake hook, proxy, and task events are implemented across Mock,
> GTK, Win32, and Cocoa (B-666); a lane without the hook applies commands at the next
> event, as described. The operation-id and wake-hook contract targets desktop event
> loops. Browser and remote domain services follow a separate seam (the optional
> `AppHost` service bridge, Chapters 17 and 41).

## Summary

- Workers post; the UI thread applies. `UiProxy` is the only cross-thread handle,
  and it is `Send`, bounded (256), FIFO, and closes with the `Ui`.
- Posting is fallible by design (`Full`, `Closed`); handle the errors.
- `TaskToken` + `TaskEvent` (`Progress`/`Finished`/`Failed`/`Aborted`) let the UI
  react to worker state; `Finished` means "worker done," and duplicates are
  delivered as-is. Send completion with `finish_lossless`/`fail_lossless`.
- The wake hook (per-lane, optional) makes a blocked `wait_event` respond promptly;
  `TasksPending` is consumed internally.
- Patterns: coarse progress, cancellation via lifetime + `TaskToken::cancel`, debounced
  background saves, external processes behind a spawn trait, values (not formatted
  strings) across the seam.
- The Job Runner example edits in-memory command definitions and runs user-configured
  executables directly, without shell parsing or durable persistence.
- No async runtime, on purpose: blocking platform loops, a small dependency set, and
  a mechanism apps can compose runtimes above.

## Try it

1. Write a Mock test with a worker that posts ten text updates and a `Finished`;
   drain with `dispatch_events` and assert exact order and final widget state. Then
   drop the `Ui` first and assert the worker's next post observes `Closed`.
2. Deliberately overflow the queue (post 300 commands without draining) and observe
   `TaskSendError::Full`. Then send the final `Finished` with `finish_lossless` while
   the UI thread drains, and confirm it arrives.
3. Convert a blocking operation in one of your examples into the debounce pattern:
   idle timer → serialize → background write → status on failure. Keep widget
   access entirely on the UI thread.
4. Try adding and editing a Job Runner command, then run
   `cargo test -p native-gui-examples --test showcase_data_tours job_runner` to
   verify both interactions on Mock.

*Sources:* `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` (`task_proxy`, `drain_task_commands`),
`crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs` (wake hooks), `apps/native-gui-examples/examples/gui_background_tasks.rs`,
`apps/native-gui-examples/examples/mock_background_tasks.rs`, `apps/native-gui-examples/examples/gui_process_monitor.rs`,
`apps/native-gui-examples/examples/mock_process_monitor.rs`, `apps/native-gui-examples/examples/gui_job_runner.rs`,
`apps/native-gui-examples/examples/mock_job_runner.rs`, `apps/native-gui-examples/examples/common/job_runner.rs`,
`apps/native-gui-examples/examples/common/showcase_data_apps.rs`.

**Next:** [Chapter 16 — Persistence and Settings](ch-16-persistence-settings.md) →
