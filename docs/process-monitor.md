# Process Monitor: launched-job termination

The Process Monitor displays only the job it launches, not a machine-wide task manager. Start runs the entered command through `sh -c` (Unix) or `cmd /C` (Windows). The process list refreshes while the job runs.

- **Kill** asks for confirmation, then immediately terminates the selected PID only. With no selection, the target is the launched root. Surviving descendants remain visible under an exited-root anchor.
- **Kill tree** asks for confirmation, then terminates the selected process and its descendants. With no selection, it targets the whole launched job.
- **Cancel** needs no additional confirmation and stops the whole launched job, not merely the shell. Closing the monitor also cancels its job.

Unix launches use a private process group. Tree termination sends SIGTERM, then escalates to SIGKILL after 300 ms. Individual termination rechecks group membership; delayed per-PID escalation checks the process start time as well. Processes that deliberately leave this group are outside its containment boundary.

Windows launches start suspended, are assigned to a Job Object, and resume only after assignment succeeds. A failed assignment fails the launch rather than running an uncontained child. Single-process termination validates Job Object membership; whole-job termination uses TerminateJobObject.

PID 0, PID 1, the monitor itself, and processes outside the launched job are refused. Confirmation identifies the PID and executable; declining sends no termination request. An expired selection does not silently retarget the root. Permission failures and vanished processes are included in kill reports.

Headless coverage uses a deterministic process-table double plus short-lived processes created by the tests themselves. No arbitrary host process needs to be terminated. Native Windows/macOS UI behavior still requires platform testing.
