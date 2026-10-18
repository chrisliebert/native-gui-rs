# BENCH-001: equivalent-workload contract v1.1.0

Base freeze date: 2026-10-03 UTC. Base contract ID: `BENCH-001/1.0.0`.
Addendum freeze: 2026-10-18 UTC. Addendum release ID: `BENCH-001/1.1.0`.
Owner: B-770 (base), B-783 (section 7), B-1235 (section 8). Parent: [epic](epic.md).
Machine constants and admission vocabulary:
[contract-v1.json](contract-v1.json). Executable conformance examples:
[benchmark_contracts.rs](../../../crates/native-gui/tests/benchmark_contracts.rs),
[dedicated fixtures](../../../crates/native-gui/tests/fixtures/benchmark_contracts/), and the
[W2-L generator conformance suite](../../../tests/benchmarks/test_w2l_contract.py).

This is a workload/protocol freeze, not adapter approval, runtime evidence,
a performance result, or a claim of framework support. No timings were taken.
The base `BENCH-001/1.0.0` data above is unchanged; B-783 added the additive
`w2_large_grid` section (addendum release `BENCH-001/1.1.0`, section 7) with the
W2-L fixtures, per-cell limits, admission rules and the Native GUI feasibility
audit, and B-1235 adds the additive analysis/pre-registration section (same
release, section 8). The top-level JSON `contract_id` intentionally remains
`BENCH-001/1.0.0` so base runners and fixtures continue to identify the base
freeze; each addendum carries its own `contract_id`/`amends` identity. B-784 owns the
native campaigns and B-785 the proof bundles; B-771 owns calibration;
independent reviewers must approve each adapter's equivalence before any scored
run. A blocked cell remains visible.
W4 is an optional post-core extension and is not frozen/scored by this version.
W1-W3 apply to all six frameworks. W5-W6 are required for Native GUI and Tauri;
the other four must remain explicit `not-run` optional cells.

## 1. Immutable identity and admission

The JSON constants and this document are jointly normative. Disagreement,
unknown keys in result records, changed traces, or missing fixture evidence
invalidates admission. Hash both files, expanded traces and encoded datasets
with SHA-256 in each bundle; fixture tests are conformance tests, not signatures.
Any workload, budget, endpoint, transport or estimator change requires a new
contract version and fresh paired runs. Never merge versions, profiles, scales,
renderers, component-backed versus minimal grids, or operating systems.

Select the latest non-prerelease stable release published by 2026-10-03
23:59:59 UTC for each comparator and its compatible runtime/compiler pair.
Pin an exact release/commit, source and dependency lock hashes, release date
and official documentation/license URLs at admission. The freeze does not
invent current version numbers. native-gui uses a pinned reviewed repository commit.
A unavailable/illegal runtime stays `not-run` with reason; an absent adapter
is `not-implemented`; an API inability demonstrated by review/reproduction
is `unsupported`. These are distinct from failed execution.

Renderer selection precedes measurement: use the framework's documented
production default at the selected version, explicitly resolve it on the host,
and pin backend features and fallback policy. A renderer fallback or system
webview update splits the cell and requires revalidation. Alternatives are
separate tracks, not best-of selections. native-gui uses the host native backend
(GTK4/Win32/Cocoa), never Mock; eframe pins egui plus renderer; iced pins
renderer/backend; Slint pins compiler/runtime/backend; fltk-rs pins FLTK and
binding/build options. Extra grid components/plugins require version, license,
source and equivalence review and receive a separate component-track identity.

Tauri uses release Rust host plus local bundled DOM/TypeScript frontend,
no dev server/devtools/network assets. Pin CLI, plugins, package manager,
frontend lockfile/assets and WebView2/WKWebView/WebKitGTK actual runtime.
The common Rust core computes filter/sort/search/persistence in every adapter;
Tauri receives bounded viewport slices, not a repeated full-dataset transfer.
Use one `invoke` command per user semantic operation and one producer event
per batch, with sequence acknowledgements. Viewport responses contain at most
44 rows x visible columns. Extra transport calls/bytes must be recorded.
No JS framework is required; idiomatic React/Vue/etc. is a separate track.
Native adapters consume the same core outputs and producer envelopes.

## 2. Geometry, representation and deterministic inputs

All sizes are logical pixels; record actual display scale and refresh.
W2/W2-L/W3/W5 use a 1200 x 800 client viewport, 40 visible data rows,
18 px row height, 24 px header and fixed 120 px columns, with 8 visible
columns. Vertical overscan is exactly 2 rows at each edge (max 44);
horizontal culling is the requested 8-column band with no extra columns.
Use the same installed monospace font file/hash at 14 px, no wrapping,
ellipsis for overflow and a full-value inspector for selection.
Form layout is 10 group rows, each with text/checkbox/integer/choice columns
of 280 px width and 64 px row height; scrolling may reach every field.
Preserve native readable controls and focus.
Record unavoidable native geometry differences; oracle checkpoints must still
show the requested IDs/values and must not be obscured, blank or clipped.
Do not award latency based on callbacks, DOM mutation or render submission.

Seeds: form 17, table/grid 770, log 771, payload 772, lifecycle 773.
Use unsigned 64-bit arithmetic with explicit wrapping only in the mixer below.
For row ID `r` (zero based), column `c`, seed `s`, define:

```text
mix(s,r,c) = ((s XOR (r * 6364136223846793005 mod 2^64))
             + c * 1442695040888963407) mod 2^64
cell(r,c), repeated four-column groups:
c mod 4 == 0: unsigned integer mix(770,r,c) mod 1000
c mod 4 == 1: string "r" + decimal(r) + "/c" + decimal(c) + "/café/雪/"
             + ("x" repeated (8 if r mod 10 != 0 else 256))
c mod 4 == 2: boolean ((r+c) mod 2 == 0)
c mod 4 == 3: unsigned integer floor(r/7) mod 100
```

Cells are typed, integers never floats; UTF-8 Unicode is deliberate fixture
data, not locale-dependent formatting. IDs remain stable through order changes.
Canonical row encoding is compact JSON `[id,[cell0,...]]` followed by LF;
no BOM, spaces, escaping non-ASCII, platform newlines or trailing extra records.
Export uses this encoding in current logical order, including committed edits.
Save form encoding is compact JSON arrays in field-ID order, followed by LF.
Canonical digests are SHA-256 of exact bytes; the noncryptographic FNV-1a-64
fixture fingerprint (offset 14695981039346656037, prime 1099511628211,
wrapping multiply) is only a cheap independent conformance sentinel.
Golden small records and independent count/order checks must precede scale runs.
Full-data SHA-256 verification streams independently outside scored intervals;
export writing/fsync and closing the file are inside export completion.

Resident profile: common Rust core holds identical decoded columnar data
(u64 arrays for numeric fields, byte booleans, UTF-8 arena with u64 offset/length
pairs for text), plus stable u64 row IDs/order indices; include storage,
overlays, caches, native/DOM state and copies in memory. Parsing/loading is
scored separately and included in startup, not interaction-only measurements.
Lazy profile: immutable canonical JSONL plus little-endian u64 byte offsets
(one offset per row and terminal offset), actual file I/O, identical page-cache
mode, an LRU cache of at most 4096 decoded rows AND 16 MiB (evict until both
hold), including string bytes. Mutable edits use a common Rust overlay.
The canonical backing file remains immutable. No synthetic on-demand formula
may replace disk reads in lazy runs. Generate files/oracles before scoring;
record encoded bytes, decoded logical bytes, length distribution and compression
ratio (uncompressed/compressed bytes with named compressor/options).

## 3. Exact traces and correctness

Indices below start at zero. Expand and hash each semantic trace before replay.
Replay through genuine UI navigation, keyboard/pointer controls and supported
editing APIs, not model mutation hooks. A semantic text replacement means
focus, select-all, type the literal, then commit with Enter; checkbox means
focus and Space; choice means focus, Home, `value` Down keys, Enter.
Record both semantic and physical event counts. Commands are never coalesced
or omitted per framework. Navigation before an edit is part of its time.
All checkpoints include logical state AND externally visible evidence.
Sequential scroll and random jumps use the same common visible "Go to row"
ordinal input plus Enter, driving the view's supported scroll/navigation path.
Horizontal traversal uses an analogous "Go to column" input. The ordinal is
in the current filtered/sorted order, not the stable row ID. v1 normalizes
scroll navigation to ordinal UI commands rather than pixel thumb positions:
million-row extents cannot map each row to a unique physical thumb pixel.
Focus/select-all/type/Enter is inside each operation. No observer-side direct
model-position setter may replace genuine UI dispatch; no adapter may bypass
its supported view path. Wheel/drag behavior is a separately labeled extension,
not a replacement measurement. Unreachable ordinals fail feasibility rather
than rounding the requested work differently across frameworks.

### W1: settings form

40 fields: for group `g=0..9`, IDs `4g..4g+3` are text, checkbox, integer,
choice. Initial values: `"seed17-g"`, false, 0, `"A"`. Choices A/B/C.
Text is trimmed on validation/save and invalid if empty; integer is valid only
for 0..100 inclusive (invalid values retained visibly); checkbox/choice valid.
Error labels are exactly `"required"` and `"range"`; Save is enabled iff all
fields valid. Error state refreshes after each commit.

For `t=0..249`, group `t mod 10`, perform these four actions in order:
text `""` if `t mod 5==0`, otherwise `" v<t> "`; checkbox Space toggles;
integer `-1` if `t mod 7==0`, otherwise `t mod 101`; choice `t mod 3`.
This is exactly 1000 edit/validation actions, with a full validation/enabled
oracle after every action, not merely final Save.
Then reset all 10 texts to `" final<g> "` and all integers to `g`
(20 repair actions, checkbox/choice unchanged). Starting at field 0, traverse
40 Tab transitions through IDs 1..39 then Save (ID 40); Shift-Tab returns
to field 39. Resize 1200x800 -> 960x640 -> 1200x800; verify no missing field.
Activate Save once; atomic isolated-file save, fsync and visible `"Saved"`
must agree with normalized state. Final checkbox groups are all true (25
toggles each); final choice for group `g` is `(240+g) mod 3`.
Do not count navigation/repair/resize/save as substitutes for the 1000 edits.
The expanded W1 trace is compact JSON-array records plus LF:
`["text",field_id,literal]`, `["toggle",field_id]`,
`["integer",field_id,value]`, `["choice",field_id,index]`.
Repairs are text then integer per group in ascending group order.
Traversal records are `["focus",0]`, `["tab",id]` for IDs 1..40,
`["shift-tab",39]`; resize records are `["resize",width,height]`;
final record is `["save",40]`. There are exactly 1065 semantic records.
Its independently computed fixture fingerprint is `742fc84974d9cfeb`.

### W2: base data browser, 10k and 100k x 8, resident

Reset seed 770, ascending ID order. One compound trace:
filter `r mod 10==0`; stable sort by column 3 ascending, column 0 descending,
then ID ascending; 1000 vertical actions at 60 Hz, requested top index
`min(floor(i*(M-40)/999), M-40)` for `i=0..999`, where `M` is match count.
Then 1000 jumps with top index `mix(770,i,0) mod (M-39)`;
override jumps 0,1,2 with 0, floor((M-40)/2), M-40.
Every scroll/jump must show exactly the next 40 matching row IDs and values.
Select matching row at position floor(M/2), expose full-value inspector.
For `i=0..99`, navigate to matching row position `i`, column 1; replace text
with `"edit<i>"`, commit, navigate away and reopen to verify.
Export all matching rows in that frozen sort order; validate count, full ordered
ID digest, edit map, bytes and visible `"Exported <M>"`. No sort key is edited.
The independent oracle must not use the adapter's ordering/index implementation.

### W3: log viewer, 100k and 1m initial lines

Line `i` is `"<i>:<ERROR if i mod 100==0 else INFO>:seed771"` plus LF.
Each line has a stable sequential u64 ID. Retention capacity is
`initial_count+60000`, so none of the required lines may be dropped.
Append 600 batches of 100 lines, scheduled every 100 ms starting at t=0,
for a 60 s offered interval. IDs continue from initial_count.
FIFO producer queue capacity 10 batches; overflow explicitly records rejected
IDs and fails lossless correctness. Drain deadline: 10 s after offered interval.
Applied count must equal initial+60000, with no duplicates/gaps/reordering.

At each 250 ms boundary `p=0..239`, interleave a W1 single text probe:
replace with `"probe<p>"`, validate, show normalized value; 100 ms visible
deadline. Replay identical probes in a separate no-feed baseline.
At integer seconds `k=0..59`, search literal `"ERROR"` over the then-accepted
prefix (record accepted watermark and wait for that prefix to be applied within
the search operation); jump to last match and verify ID/text.
At `k+0.5` s scroll to top ID floor(k*initial_count/60), verify 40 rows.
Coincident dispatch order is producer enqueue, probe, search/scroll.
Search count at watermark `n` is floor((n-1)/100)+1 for n>0.
After drain verify first/middle/last rows, full line bytes/digest, final search
count and every batch sequence. Queue timestamps and missed probe deadlines
remain in raw records. No feed-pausing to improve response.

### W5: worker-to-visible delivery, Native GUI/Tauri required

Six independent cells: payload 1024/65536/1048576 bytes x 1/10 batches/s,
60 s each, total 60/600 batches. Batch `i` body is ASCII `"x"` repeated
`payload_bytes-1` followed by LF: valid UTF-8 of exact byte length.
Envelope is compact JSON `{"seq":i,"body":body}` in exactly that key order,
with JSON-escaped LF inside body and no envelope terminator; body bytes are
goodput, envelope/transport bytes reported separately. Common Rust producer runs in a
worker; enqueue at `i*1e9/rate` ns with a FIFO capacity of 10 batches.
Every adapter parses the same envelope, verifies all bytes, accounts sequence,
and displays latest sequence, cumulative body byte count and first 80 body
characters in a fixed summary viewport. Native direct transport still parses;
Tauri IPC/serialization is diagnostic, never compared to an invented zero seam.

Accepted means enqueue completed; offered, accepted, applied, verified, visible,
rejected and late counts are distinct. No replacement/coalescing of queued
batches. Each applied batch must have a separately observable summary update
before the next is presented. Backpressure rejects explicitly, does not move
offered timestamps. Loss or unresolved visibility makes that cell failed.
Drain is 10 s; late means accepted-to-visible >100 ms. Verify full concatenated
body digest, exact count/sequence, final bytes = size*rate*60 and viewport.
Report goodput = verified body bytes / (last verified completion - first offered
timestamp), including drain; timestamps never use integer-second truncation.

### W6: lifecycle, Native GUI/Tauri required

Persistent parent retains the seed-773 identity and W2 10000x8 resident dataset
once; never reload it per cycle. Fresh secondary view has default ID order.
100 cycles; each opens a real secondary view, populates, acknowledges first
action, filters `r mod 10==0`, sorts column 3 ascending then ID ascending,
jumps to first/middle/last matching viewport, selects middle row, edits its
column 1 to `"cycle<i>"`, verifies reopened cell, exports 1000 rows.
Edits use a per-view overlay discarded on close: next cycle must see seed data.
Close through the supported UI lifecycle primitive, drain owned pending work
within 10 s, quiesce 5 s, sample retained memory and surviving owned processes.
After cycle 99 quiesce an additional 30 s, then sample final plateau.
Capture parent baseline after initial 30 s no-feed quiescence, before cycle 0.
Do not substitute hide for destroy; if only hide is supported mark the destroy
cell unsupported and disclose a distinct diagnostic hide/reuse track.
Parent must remain responsive and view resources released; caches/allocator
retention are recorded, not automatically called leaks. Record primitive,
per-cycle reopen latency, resource handles and process identities.

### W2-L: independent large-grid scenarios (B-783/B-784 gate)

Every 10k/100k/1m x 8/32 x resident/lazy cell is required on each measured OS
for all six frameworks. No implied support from row_count. Each operation
below resets to identical seed data and cache mode; never carry mutations or
warm indexes from another scenario. Required exact budgets:

| Scenario | Trace and oracle |
|---|---|
| Populate | Open actual fixture, parse/index, install view, first action acknowledgement; first/middle/last 40 rows and last column inspected |
| Sequential scroll | 1000 actions at 60 Hz; top=floor(i*(N-40)/999); 40 displayed IDs/values per action |
| Random access | 1000 jumps; top=mix(770,i,0) mod (N-39), first three overridden to 0, floor((N-40)/2), N-40; band starts at 8*(i mod (C/8)); exact cells per checkpoint |
| Filter | Four independent predicates false, r mod 100==0, r mod 10==0, true; counts respectively 0, N/100, N/10, N; exact full ordered IDs; empty-state label `"0 rows"` |
| Sort | Two independent sorts: (column3 asc, column0 desc, ID asc) and (column3 desc, column0 asc, ID asc); full order digest and tie-break verification |
| Edit | 1000 distinct rows r=(i*7919) mod N; column1, `"edit<i>"`; navigate/commit/reopen all, including offscreen rows, full overlay/export digest |
| Update | 600 batches x100 updates every100 ms over60 s; sequence j=100*b+u writes column1 at r=(j*7919) mod N to `"update<j>"`; FIFO10, drain10 s, lossless; last-write-wins independent oracle |
| Loaded trace | During update, 1000 scroll probes at i*60/1000 seconds, top=mix(770,i,0) mod (N-39); 100 ms deadline; viewport oracle uses recorded applied watermark, verifies exact last-write values |
| Export/close | All N logical rows in ID order after scenario-specific edits/updates; streaming bytes/digest, count and fsync; close/drain10 s/quiesce30 s retained resources |

Update and loaded trace are one simultaneous scenario. Editing 32-column cells
includes horizontal navigation to inspect column31 at first/middle/last row.
Export/close is both a standalone baseline scenario and the terminal
verification phase of edit/update scenarios; each has its own result identity.
Column culling never excuses unverified hidden data. Record realized cells,
model access counts, decoded/resident rows, bytes read, cache capacity/evictions,
scroll extents, overflow checks, refresh and selection behavior. Independent
full-data oracle plus viewport observer is mandatory; a screenshot/model count
alone is inadequate. Synthetic generation is diagnostic only for lazy profile.

## 4. KPI protocol, limits and practical margins

Normative KPI units/endpoints/floors are in the JSON. All timestamp durations
use calibrated monotonic ns internally, reported ms or seconds as specified.
Visible means compositor-confirmed presentation or a common calibrated external
changed-region observer. `requestAnimationFrame`, acknowledgement and submission
are different diagnostic endpoints. Unobservable presentation is `unsupported`
for visible-latency KPI, not a synthetic zero or a replacement ranking.

Limits per owned adapter group: resident/private memory 4 GiB sampled every
50 ms, artifact disk 8 GiB, minimum host headroom 6 GiB RAM and 12 GiB disk.
Preflight capacity failure yields `not-run`; stop only owned processes on
overrun. No shared cache deletion/flush or browser-service termination.
Startup timeout 120 s; W1/W2 full trace 300 s (including paced actions);
each grid scenario 300 s, except update offered60 s+drain10 s; W3/W5
offered60 s+drain10 s; W6 1800 s total, each open/populate/use/export 10 s,
close/drain10 s plus quiesce5 s. Build timeout1800 s; observer idle windows30 s.
Limits are ceilings, not sampled measurements; exceeding a ceiling fails with
right-censoring at the actual boundary. Final correctness checks never fabricate
completion time for unfinished work. Instrument peak between periodic samples
where OS allows; declare sampling misses.

Startup includes file loading and first acknowledged scripted action.
Task completion includes genuine inputs, queueing, computation, visible result
and named save/export durability. Memory/CPU includes parent/worker/native
controls, renderer/GPU/utility services and Tauri webview. Dedicated profiles
plus OS attribution must identify shared services and avoid double counting;
unresolved attribution invalidates total-resource cells. Enumerate owned process
IDs/creation identities; never assume ancestry is sufficient.

Idle: no feed, caret blinking disabled equally, no animation, 5 s quiet warm-up
then 30 s each focused/unfocused/minimized; transitions excluded and disclosed.
Memory measures baseline/steady/peak/final; CPU uses OS cumulative CPU-seconds.
Wakeups unavailable on a platform remain `unsupported`. GPU is optional.
Wakeups, miss-rate and bytes/cycle slope are exploratory in v1: **no scored
margin**, no wakeups-as-energy or retained-memory-as-leak claims.

Clean build: offline prefetched locked dependencies, isolated empty target,
release opt-level3/LTO off/codegen-units16, jobs=4, incremental off.
Record incompatibilities rather than silently changing optimization.
Iteration: same isolated warmed target, replace W1 success text `"Saved"` with
`"Saved!"`, rebuild; Rust-core edit and Tauri frontend-only edit are separate
cells, not compared as interchangeable work. Include frontend bundling/linking.
Acquisition is separate. Shipping records executable, installed app-only,
bundled-runtime and compressed-installer bytes separately; prerequisites named.
Never compare compressed vs installed sizes or charge system webview only to
Tauri. No LOC-to-productivity or CPU-to-battery claims.

## 5. Sampling, estimators and verdicts

One unscored warm-up launch per cell/session. Exactly 30 independent paired
blocks per session, two distinct same-host sessions; each framework once per
block. Shuffle six IDs with Fisher-Yates from low32 of mix(770,block,session)
using LCG state=(1664525*state+1013904223) mod2^32, j=state mod(i+1).
W5/W6 shuffle only Native GUI/Tauri. Record expanded order before runs.
Process-cold / warm-filesystem-cache is primary; safe dedicated-host cold-cache
and offscreen are separate diagnostic tracks. Never time on this shared host.
Exclude infrastructure-invalid blocks only with reasons and publish originals;
crash/loss/timeout remains failed, not an outlier to delete.

Per launch: nearest-rank percentiles (index ceil(p*n)-1) for actions;
median per-launch summaries, including median of per-launch p50/p95/p99.
Bootstrap paired whole launch blocks, 10000 resamples, seed770, percentile95%
intervals; never resample correlated actions as independent launches.
W1 edits, W2/grid scroll/jump/edit each have 1000 actions; W3/W5/W6 explicit
counts override that generic target. Tails with fewer than 1000 observations
per launch or fewer than 10 observations above the nominal percentile are
exploratory (including p99 for W3/W5/W6), not headlines.

Primary family per OS/session is Native GUI versus five comparators, W1 startup/task,
W2 task at both base scales and W3 loaded-probe p95 at both scales (30 tests).
Use two-sided paired randomization tests on per-block differences, exact sign
enumeration if feasible otherwise10000 seeded sign flips, add-one p-value;
Holm familywise alpha0.05. W5/W6/grid are separately predeclared exploratory
families until their analysis/review package freezes hypotheses before timing.
No retrospective primary selection. Grid public numerical claims still require
B-785 independent reproduction and a prespecified family in a new analysis
manifest, not a claim inferred from this document.

Absolute delta=N-C; percent delta=100*(N-C)/C; lower-is-better benefit=C-N
(or 100*(C-N)/C); throughput benefit=N-C (or 100*(N-C)/C).
Speedup=C/N only for equivalent-task duration; zero denominators `undefined`.
Both absolute and relative practical floors must hold:
margin=max(absolute_floor, relative_floor*C). Threshold units match KPI units.
Benefit CI wholly beyond margin plus Holm/repeat-session/calibration gates
permits win; wholly below negative margin permits loss; wholly inside
[-margin,+margin] permits practical equivalence; otherwise inconclusive.
For relative-only floors use the relative CI; no ratios for zero baselines.
Deterministic shipping bytes have no significance claim. Observer resolution
must be finer than the claimed effect; observer overhead must be <=1% of task
and clock/observation error <=1 ms for latency, otherwise cell diagnostic.
No composite winner, extrapolated scale or framework-wide headline.

## 6. Feasibility matrix and publication rejection

The explicit base matrix and every grid axis cell are in
[contract-v1.json](contract-v1.json). All required adapter cells initially
`not-implemented`: this freeze has not admitted any equivalent-task adapters.
This is an honest feasibility-review queue, not invented unsupported capability.
Required reviewers: common-core/oracle, native/UI path, licenses/versions,
resource ownership and independent adapter-equivalence reviewer (not author).
For every matrix cell, admission must attach those identities, source evidence,
exact UI primitives, virtualization/storage/transport choices, and a reason
and remediation reference for gaps. B-783 must audit large-grid last-row/column,
index/coordinate overflow, selection/edit/refresh and memory bounds on actual
backends; source/API availability alone cannot promote a cell to `measured`.
Windows/macOS duplicate this full matrix under their host identity; until native
campaigns run their cells are `not-run`, never borrowed Linux results.

Record status separately from verdict: measured/failed/unsupported/not-run/
not-implemented/invalid. Only complete, correct, calibrated `measured` pairs
may produce deltas. A missing or incomplete cell stays visible with null KPI
and reason, never default zero. The fixture result schema exercises rejection;
it is synthetic, is not measured evidence, and cannot be published as a score.

Mandatory provenance for actual results:

- contract/version/document hashes; dataset/expanded trace/oracle SHA-256;
  operation/scale/profile/viewport/cache identity; run/session/block/action IDs;
- UTC date and monotonic raw timestamps, marker/observer method, error,
  resolution/overhead calibration and raw sample/counter artifact hashes;
- repo commit, clean tree or dirty-tree content hash; adapter source/dependency
  locks, toolchain/flags/jobs, framework/backend/renderer/component versions;
- host CPU/GPU/RAM/architecture/emulation/OS/kernel/driver/power/display and
  refresh/scale/font hashes; process ownership, OS counter semantics, attribution;
- Tauri frontend/CLI/plugins/asset locks and actual webview engine/runtime;
  official admission docs and licenses;
- input/accepted/applied/visible counts, full oracle hashes, visible checkpoint
  evidence, failures/censoring/loss/queue data and declared limits;
- build/replay/analyze commands, run order/cache/warmup, analysis version/seed,
  sample/failure counts, independent reviewer identity/signoff, immutable
  checksum manifest and generated report/raw links.

Reject comparisons with unequal work, endpoints, limits, units, optimizations,
profiles, fixture hashes, geometry or architecture, or a renderer different
from that cell's admitted renderer manifest; missing/invalid
hashes/provenance; nonfinite/negative durations or byte values; uncalibrated or
internal-only visibility; timeout/loss/oracle failure; unowned resource totals;
incomplete sampling; or unsupported/not-implemented/not-run cells. Preserve
these records as failed/invalid/gap evidence with reasons, never erase them.
Report all six comparators, every scale/profile and loss, not only fast successes.
Independent report regeneration and rebuild/replay precede publication; claims
revalidate within 90 days and after material webview/renderer/host changes.

## 7. W2-L large-grid addendum 1.1.0 and Native GUI feasibility audit (B-783)

B-783 freezes the W2-L large-grid fixtures, per-cell limits and admission rules
**additively**. The machine constants live in a new top-level
`contract-v1.json` key `w2_large_grid` whose identity is `BENCH-001/1.1.0` and
whose `amends` field is `BENCH-001/1.0.0`. The base document and every base JSON
value (including `contract_id`, `workloads["W2-L"]` and the 12-cell
`grid_feasibility` matrix) are **unchanged**; no existing hash or value was
rewritten. Any later W2-L change that alters these constants still requires a
new version and fresh paired runs.

This addendum is fixtures/rules/feasibility only. **No timings were taken, no
comparative result exists, and no million-row or performance claim is permitted
from it.** Scale completion and KPI numbers belong to B-784; publishable claims
belong to B-785.

### 7.1 Seeded ground-truth fixtures

`scripts/benchmarks/adapters/common.py` extends the shared generator with
`generate_w2l_trace`, `w2l_oracle` and the closed-form operation helpers; the
canonical trace concatenates the nine independently reset scenarios, each
introduced by a `["scenario", …]` record. The frozen golden values for the
`10000x8/resident` cell are stored in `w2_large_grid.fixtures` and recomputed
independently by two suites:

- `crates/native-gui/tests/benchmark_contracts.rs` — Rust conformance (FNV-1a trace
  fingerprint and export sentinel).
- `tests/benchmarks/test_w2l_contract.py` — Python conformance (same FNV-1a
  sentinel plus the canonical SHA-256 trace/export digests).

| Fixture (`10000x8/resident`) | Value |
|---|---|
| Trace records | 4620 |
| Trace FNV-1a-64 fingerprint | `77000e26cd1dd444` |
| Trace SHA-256 | `99ef4c06f63a0dc8a001486d837565dbc066ec7240aa7f296361849e4f87ac93` |
| Export bytes (seed rows, ID order) | 1428266 |
| Export FNV-1a-64 sentinel | `644e8476c198f1e6` |
| Export SHA-256 | `575a4f294f8d2a0d6a1a5af45241494b211207f2f47414119c34406cc3ef576d` |

The closed-form oracles (scroll/jump tops in band with the last row reachable,
column bands at `8*(i mod (C/8))`, `(i*7919) mod N` edits distinct, `(j*7919)
mod N` updates last-write-wins, filter counts `0 / N/100 / N/10 / N`) are
asserted for every 10k/100k/1m × 8/32 axis.

### 7.2 Admission rules

A W2-L cell is admissible only when its result record carries the frozen
identity plus real correctness evidence. The decisive rule, enforced in both
suites, is:

- **A reported or lazy `row_count` alone is never proof of large-grid support.**
  A claim that declares a row count but no other evidence is rejected with that
  reason. `measured` additionally requires a valid 64-hex full-order digest,
  viewport checkpoints, reopen-after-edit verification, lossless update
  accounting, an independent oracle and realized-cell/access counts, and a
  declared row count equal to the contract row count.
- Rows, columns, profiles and statuses must be members of the frozen sets;
  out-of-band axes, unknown frameworks and unknown statuses are rejected.

Per-cell limits (`w2_large_grid.cell_limits`): max cell 1024 UTF-8 bytes, max 32
columns, 1,000,000 required rows (10,000,000 optional stress only), resident
decoded rows 1,000,000, lazy LRU cache 4096 rows **and** 16 MiB, 64-bit indices,
and a 32-bit scroll extent that still covers 1m rows at 24 px but wraps at
89,478,485 rows.

### 7.3 native-gui source audit (what is and is not supported today)

Source-read evidence, not speculation. Nothing below is a performance result.

| Area | Evidence | Status today |
|---|---|---|
| Virtual model trait | `crates/native-gui-core/src/widgets.rs:1422-1447` | Exists: `row_count`/`col_count`/`value_at` + formatting/editing/renderer/span hooks. |
| Simple resident model | `crates/native-gui-core/src/widgets.rs:1453-1470` | `Vec<Vec<String>>`; `col_count` reads the first row, so ragged rows under-count. |
| Manager storage | `crates/native-gui-core/src/ui.rs:2391-2400` | `set_data_grid_rows` clones `rows.to_vec()` into the shared `WidgetSpec` **and** forwards to the backend. `set_data_grid_model` moves the box to the backend only. |
| Mock backend | `crates/native-gui-mock/src/lib.rs:1083-1104` | `set_data_grid_rows` clones again; `set_data_grid_model` **drops** the model (`_model`), so Mock cannot host or verify a virtual model. |
| GTK backend | `crates/native-gui-gtk/src/lib.rs:6355-6376` | Clones rows into `SimpleDataGridModel`; sets content extent `(row_count*24)` and `(col_count*120)` as **i32** (silent wrap above ~89.4M rows). Draw is clip-culled (`:4660-4712`), so only visible cells call `value_at`. |
| GTK scroll anchor | `crates/native-gui-gtk/src/lib.rs:909-924` | `last_row_bottom` uses `f32`; imprecise above ~16.7M rows (visibility predicate only). |
| Win32 backend | `crates/native-gui-win32/src/lib.rs:923-968`, `:982-983`, `:14297-14301` | `data_grid_row_heights`/`col_widths` rebuild full `Vec<i32>` + prefix sums on **every** hit-test and paint; painting then culls with `partition_point`, but the O(rows) allocation stays. i32 prefix sums wrap at ~89.4M rows (1m fine). Model editing is wired (`:15054`). |
| Cocoa backend | `crates/native-gui-cocoa/src/lib.rs:3619-3646`, `:4301-4308` | `NSTableView` is the only truly virtualized consumer: `row_count` from the model, per-visible-cell `value_at`. Since B-874 a grid's cells are created `setEditable:is_grid` (`:4104`), `tableView:willDisplayCell:forTableColumn:row:` applies the model's `GridCellAttr` (`:4567-4647`), and `tableView:shouldEditTableColumn:row:` admits the in-place editor only for a model `GridCellEditor::Text` cell (`:4655`), committing through `DataGridModel::set_value_at` (`:4686-4719`). Both paths need a model-backed grid: `set_data_grid_rows` stores `model: None` (`:9884-9887`), so a resident-row Cocoa grid stays read-only, as on Mock. |
| Lazy/file-backed profile | — | **Not implemented** anywhere; `DataGridModel` exposes no file/I-O hooks. A lazy adapter must implement the trait externally. |
| Editing | GTK `:5172`, Win32 `:15054`, Cocoa `:4686-4719` | Model `set_value_at` is wired on GTK, Win32 and Cocoa; each lane opens its in-place editor only for a model `GridCellEditor::Text` cell. Cocoa reaches it only through a `DataGridModel`: a resident-row grid has no editor. |
| Selection | `DataGridModel` + backend `set_data_grid_selection` | Shared `GridSelectionGesture` exists; Mock discards selection. |

Explicit non-claims: native-gui does **not** today demonstrate bounded-memory
million-row behavior or a working lazy/file-backed grid. Cocoa's grid formatting
and editing are implemented (B-874) but carry no macOS runtime evidence yet.
The 12 `grid_feasibility` cells therefore stay `not-implemented` in 1.0.0 and
must remain so until B-784 supplies evidence.

### 7.4 Library gaps filed for follow-on work (not fixed here)

B-783 owns fixtures/rules only and must not edit `crates/native-gui-core`; these real
gaps are reported for the coordinator to file as normal parity rows:

1. **Mock drops the virtual `DataGridModel`** (`native-gui-mock/src/lib.rs:1094-1104`):
   retain the model and expose `row_count`/`col_count`/`value_at` for headless
   conformance, so Mock can host a large virtual fixture.
2. **Eager resident duplication** (`ui.rs:2391-2400` + each backend): one
   `set_data_grid_rows` allocates at least two full copies; a shared/borrowed
   resident path would bound memory.
3. **Win32 per-event O(rows) metric rebuild** (`native-gui-win32/src/lib.rs:923-968`):
   cache uniform extents or maintain incremental prefix sums so hit-test/paint
   are not O(rows).
4. **Silent 32-bit scroll-extent/precision hazards** (GTK `set_content_height`
   cast; GTK `f32` anchor): add explicit guards/typed errors past the
   representable range.
5. **Cocoa grid formatting/editing parity** — *resolved by B-874*: a model-backed
   `DataGrid` cell now consumes `get_attr`/`get_editor` and routes commit into
   `set_value_at` (`native-gui-cocoa/src/lib.rs:4567-4647`, `:4686-4719`), so the W2-L
   edit/formatting scenarios are feasible on macOS; macOS runtime evidence stays
   gated on the `cocoa-macos` CI cell.
6. **No lazy/file-backed `DataGridModel`** implementation or I/O hooks:
   design an optional lazy model trait/adaptor before any lazy-profile claim.

## 8. Analysis calibration, power and pre-registration addendum 1.1.0 (B-1235)

B-1235 freezes the analysis protocol **additively** in the top-level JSON key
`analysis_pre_registration`, whose identity is `BENCH-001/1.1.0` and whose
`amends` field is `BENCH-001/1.0.0`. The base document and every base JSON value
are unchanged. This section adds no timing and makes no performance claim. It
answers three questions section 5 previously left to judgment: how much noise the
measurement itself contains, what effect the design can detect, and which
analysis decisions were fixed before timing.

### 8.1 Per-host A/A null-pair calibration (at least 20 pairs)

Before a scored campaign on a host, run **A/A null pairs**: the same framework,
build, renderer, host, power mode and configuration measured twice in independent
whole launches. At least 20 valid pairs are required per host; 30 are recommended
so the 95th percentile is not an extreme order statistic.

- Per-pair relative difference is `(a-b)/((a+b)/2)`; the absolute difference
  `a-b` is retained in KPI units when the KPI is additive.
- The relative A/A noise floor is the nearest-rank 95th percentile of the absolute
  per-pair relative differences; the median and maximum are reported beside it.
- Fewer than 20 valid pairs yields **no numeric floor** and makes a directional
  claim on that host unavailable. A floor is never inferred from a different host,
  a shared runner, or a synthetic fixture.
- Host metadata is mandatory: CPU, GPU, RAM, architecture, emulation, OS, kernel,
  driver, power mode, display, refresh rate, scale, font and host ID. Moving any
  of those, or the renderer/framework version, invalidates the calibration.
- The A/A floor is a **noise gate**, not a relaxed significance test. A
  directional claim must additionally pass the practical-margin rule in section 5.
  The effective threshold is `max(A/A relative noise, relative practical floor)`,
  and the practical floor still applies on the absolute scale.
- Null pairs are recorded before scoring. They are immutable analysis inputs, not
  evidence that either arm is faster. A/A instrumentation never establishes a
  performance difference by itself.

### 8.2 Power and minimum detectable effect at 80% power

For a paired design with `n` whole-block differences, estimate
`sd = stdev(block_i native - block_i comparator)` and state:

```text
MDE_absolute = (z_(1-alpha/2) + z_power) * sd / sqrt(n)
             = (1.959964 + 0.841621) * sd / sqrt(n)
             = 2.801585 * sd / sqrt(n)
MDE_relative = MDE_absolute / comparator median
```

At the frozen `n = 30` blocks and two-sided alpha 0.05, 80% power detects an
absolute effect of `0.5115 * sd`; effects below that are not distinguishable from
noise at the declared power. The normal approximation is used **only to state
sensitivity**; inference remains the seeded paired randomization test. Fewer than
two paired blocks or a zero standard deviation yields a null MDE with a reason.
MDE is descriptive: it is not a significance threshold and does not replace the
interval, Holm or practical-margin gates. MDE and A/A noise are reported from the
raw run data by `scripts/benchmarks/reporting/report.py`; a dedicated A/A
calibration file can be supplied with `--aa-input`.

### 8.3 Hashed pre-registration manifest

The `analysis_pre_registration` JSON object freezes, before timing:

- the **primary metrics**: exactly the 30 predeclared Native GUI versus comparator
  tests (W1 startup/task, W2 task at both base scales, W3 loaded-probe p95 at both
  scales, each against five comparators, per host OS and session);
- the **exclusions**: infrastructure-invalid attempts only, with reasons retained;
  crash/loss/timeout stays failed; no slow/fast outlier deletion; no retrospective
  selection; exploratory tails stay exploratory;
- the **practical margins**: the per-KPI absolute and relative floors and the
  `max(absolute_floor, relative_floor * comparator)` combination rule; and
- the **stopping rule**: fixed 30 paired blocks in two sessions, no optional
  stopping, no replacement of measured blocks, all attempts reported.

The manifest is hashed with SHA-256 over canonical JSON: UTF-8, sorted keys,
two-space indentation, one trailing LF, non-finite numbers rejected. The hash
scope is the `hash_scope` array and deliberately excludes `manifest_sha256`
itself, so the digest is reproducible. This freeze pins
`manifest_sha256 = e049dbe2bc090ef08900038c035fb70c5516cc307f1d70c07f6114dc8f3c3fc8`.
Changing any frozen field requires a new manifest identity/freeze date and a fresh
paired campaign; a changed hash is not a version bump by itself.

### 8.4 Honest calibration status

**No A/A null pairs were measured for this freeze on the authoring host.** The
contract therefore records `host_calibrations: []` and
`calibration_status: "unmeasured-on-authoring-host"` rather than inventing a
noise floor. The calibration path is implemented and fixture-tested with
**synthetic** pairs; synthetic pairs prove the math and schema only and are never
reported as host evidence. A real record must name the host and conditions above,
carry at least 20 measured pairs, and be hashed into the report input.
