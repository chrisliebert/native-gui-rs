# Five-Year Concurrent Execution Plan: 2026-2031

> **Date:** 2026-09-12 | **Horizon:** 2026 Q4 through 2031 Q3 | **Status:** Planning baseline | **Review cadence:** monthly execution review, quarterly gate review
>
> This document turns the desktop, Canvas, advanced-controls, and mobile strategies into a concurrency model for multiple coding agents. It does not replace the capability manifests or product strategies. It defines who can work in parallel, what must be serialized, and what evidence allows the next lane to start.

## 1. Operating Model: Quarterly Direction, Two-to-Four-Week Agent Sprints

Use two planning levels:

- **Quarterly horizon:** choose the active bets, gate criteria, capacity allocation, and kill/defer decisions.
- **Agent sprint:** a two-to-four-week implementation slice with one owning backlog row, one primary file boundary, one executable verification command, and one handoff artifact.

A sprint is ready to claim only when its row names:

1. The design or contract it consumes.
2. The files/directories the agent owns.
3. The files it must not edit.
4. The Mock/reference oracle or native evidence required.
5. The verification command and expected result.
6. The next row that can consume its output.

### Claiming protocol for concurrent agents

- Claim exactly one backlog row at a time using the rules in `docs/backlog.md`.
- Re-read the backlog immediately before claiming; a row can become blocked while another agent edits its dependency.
- Treat a claimed file boundary as exclusive. If two rows need the same source file, split the work into sequential rows or create a design-only row first.
- Agents may share a contract document, fixture format, or test manifest only after the owner publishes its schema. They must not simultaneously redesign the schema in separate branches of the backlog.
- A design row produces a decision record and fixtures; an implementation row consumes that artifact. Do not claim implementation while the design row is still unresolved.
- Every handoff includes `cargo test` or the narrowest available check, plus `git diff --check` for documentation-only work.
- Integration agents own no new architecture. They reconcile completed slices, run the wider matrix, and open follow-up rows for mismatches.

## 2. Workstream Boundaries

| Lane | Mission | Primary backlog | Stable ownership boundary | Can run in parallel with | Must not overlap |
|---|---|---|---|---|---|
| W0 Release and coordination | Capacity, claims, dependency graph, release gates, docs index, CI policy | B-068, B-070, B-100, B-102, B-117, B-143, B-144 | `docs/`, CI manifests, test reports, backlog governance | Every implementation lane | Do not edit implementation files while coordinating a claimed row |
| W1 Desktop platform parity | Cocoa parity, desktop lifecycle, accessibility, DPI, threading, existing examples | M1-M15, Cocoa backlog work, B-068, B-134 | `src/backend/macos_cocoa.rs`, desktop docs, macOS test plan | W2, W3, W4, W5, W6, W7 after contracts | Do not redesign shared mobile lifecycle or advanced-control extension contracts |
| W2 Canvas and drawing | Dedicated Canvas contract, reference renderer, native paint evidence, migration guide | B-118-B-131 | Canvas types/backend branches, drawing spike, Canvas tests | W1, W3, W7, docs lane | Do not change mobile lifecycle APIs; mobile consumes the Canvas contract |
| W3 Shared advanced substrate | Optional backend extension traits, capabilities, operation/decision tokens, batching, conformance | B-069-B-070, B-103-B-106, B-132-B-140 | Shared extension modules, capability/error/event contracts, Mock fixtures | W1, W2, provider spikes | No family-specific native implementation until the contract gate passes |
| W4 PropertyGrid | Typed model, editors, validation, WYSIWYG migration | B-071-B-076 | PropertyGrid model/facade and WYSIWYG inspector integration | W1, W2, W5, W7 after B-069 | Do not modify StyledText/WebView providers or mobile host projects |
| W5 StyledText | Scintilla/Lexilla spike, bounded document API, editor capabilities | B-077-B-083 | StyledText feature modules, provider packaging, editor examples | W1, W2, W4, W7 after B-069 | Do not expose raw Scintilla messages through shared APIs |
| W6 WebView | Provider/security spike, optional browser engine, policy and script bridge | B-084-B-090 | WebView feature modules, provider adapters, security fixtures | W1, W2, W5, W7 after B-069 and entry gate | Do not add browser dependencies to default features or base `Backend` |
| W7 Mobile architecture | Host lifecycle, semantic profile, resource handles, bridge ABI, Mock mobile simulator | B-103-B-106, B-132-B-143 | Mobile design docs, `src/mobile/`, Mock mobile host, host ABI schemas | W1, W2, W3, provider/document research | Do not touch Android/iOS native controls until B-105 and B-143 gates pass |
| W8 Android | Activity/View host, JNI bridge, package, controls, services, Android conformance | B-107-B-111 | Android host project, Android backend module, Android CI/device fixtures | W1, W2, W4-W6 after B-105 | Do not change shared lifecycle/capability schemas without W7 owner review |
| W9 iOS | UIKit scene host, XCFramework, controls, services, iOS conformance | B-112-B-116 | iOS host project, iOS backend module, Apple CI/device fixtures | W1, W2, W4-W6 after B-105 and Apple gate | Do not infer iOS semantics from Android implementation without a shared-profile review |
| W10 Adoption and examples | Reference apps, pilots, migration guides, support matrices, release notes | B-111, B-116, B-117, B-131 and family delivery rows | `examples/`, migration docs, support tables, release artifacts | All lanes after their contracts stabilize | Do not add backend-specific workarounds to shared examples |

### File ownership rules

- `src/ui.rs`, `src/events.rs`, `src/widgets.rs`, and `src/error.rs` are **shared-contract files**. Only W0/W3/W7 contract rows may edit them during a sprint; all other lanes submit a narrowly scoped follow-up request.
- `src/backend/linux_gtk.rs`, `src/backend/windows_win32.rs`, and `src/backend/macos_cocoa.rs` are **desktop backend files** owned by W1 unless a Canvas row explicitly claims its Canvas section with W2 coordination.
- Mobile host projects are isolated under the paths decided by B-132. Android and iOS agents must not place Kotlin, Swift, JNI, or Objective-C types in `src/` shared modules.
- `examples/common/` is application-core territory. Native entry points may be edited by W10 or a feature owner, but platform branches belong in library backends.
- `docs/backlog.md`, capability manifests, and test matrices are W0-owned coordination surfaces. Agents append result notes; they do not rewrite another lane's history.

## 3. Capacity and Agent Slots

The five-year plans are not executable with one engineer. The following is the minimum concurrent shape for a funded quarter:

| Slot | Suggested responsibility | Minimum allocation | When required |
|---|---|---:|---|
| S1 | Shared contract and Mock/conformance owner | 1.0 FTE | Every quarter; critical path |
| S2 | Desktop/Cocoa or native backend owner | 1.0 FTE | Every quarter until Cocoa parity and desktop release gates pass |
| S3 | Canvas/reference renderer owner | 0.5 FTE | Years 1-3; then maintenance |
| S4 | Advanced-control family owner | 1.0 FTE | Years 1-5 if advanced-controls program is funded |
| S5 | Mobile architecture/Android owner | 1.0 FTE | Years 1-3 of mobile program |
| S6 | Apple/iOS and release-quality owner | 0.5-1.0 FTE | Year 1 spike, then Years 3-5 |
| S7 | Docs/CI/integration owner | 0.25-0.5 FTE | Every quarter; can rotate but cannot be implicit |

The mobile plan's two dedicated FTE and advanced-controls plan's four FTE are additive reference teams. If the same person is assigned to two slots, the quarterly gate must explicitly reduce scope. Never count a person as both W3 and W7 at 100% in the same quarter.

### Agent concurrency limits

- **Maximum shared-contract edits:** one active W3/W7 contract row at a time.
- **Maximum native backend edits per backend file:** one active row per backend file.
- **Maximum docs coordination edits:** one W0 row at a time; feature docs can be edited by their owning lane when the source contract is stable.
- **Provider spikes:** may run in parallel because they are isolated experiments, but only one provider decision can enter the shared API at a time.
- **Integration:** reserve at least 20% of every quarter for rebases, conformance, and regression repair; do not fill it with new feature scope.

## 4. Five-Year Quarterly Horizon

### Year 1: Establish boundaries and disconfirm the architecture

| Quarter | W0 coordination | W1 desktop | W2 Canvas | W3/W4/W5/W6 advanced | W7 mobile | Parallel slots | Gate |
|---|---|---|---|---|---|---:|---|
| Y1 Q1<br>2026 Q4 | Activate capacity and ownership; split rows into sprints | Cocoa baseline and M1 critical path | B-119 truthfulness audit | B-069 RFC; PropertyGrid model spike; Scintilla/WebView provider spikes | B-132/B-133 design | 6-7 | Contracts and owners are named; no lane edits shared files without ownership |
| Y1 Q2<br>2027 Q1 | Run dependency review and CI matrix design | Cocoa core widgets and event loop | B-120 API/lifecycle RFC | B-070 conformance substrate; PropertyGrid P1-P5 prototype | B-134-B-139; B-105 dual-host disconfirming spike | 7-8 | Desktop compatibility and dual-host counter app pass; otherwise mobile/advanced scope pivots |
| Y1 Q3<br>2027 Q2 | Lock annual gates and evidence templates | Cocoa dialogs/menus/accessibility | B-121 reference renderer gate; B-122 model core | PropertyGrid editors; StyledText packaging; WebView entry evidence | B-140 Mock mobile simulator; B-141/B-142 host implementation plans | 7-8 | Shared capabilities, operation ordering, and Mock lifecycle fixtures are executable |
| Y1 Q4<br>2027 Q3 | Publish annual report and rebaseline capacity | Cocoa parity pass or reduced desktop plan | B-123/B-124 native renderer parity | PropertyGrid alpha; StyledText S1-S5; WebView kill/continue decision | B-143 conformance handoff; package skeletons | 7-8 | B-143 manifest and dual-host package plans complete; no production mobile controls before this gate |

### Year 2: Productize the first proven slices

| Quarter | W0 coordination | W1 desktop | W2 Canvas | W3/W4/W5/W6 advanced | W7/W8 mobile | Parallel slots | Gate |
|---|---|---|---|---|---|---:|---|
| Y2 Q1<br>2027 Q4 | Pairwise feature CI and sprint dependency review | Desktop release hardening | B-125 images and B-126 text design/implementation | PropertyGrid P6-P8; StyledText S6-S10; WebView remains gated | Android B-108 host/bridge implementation | 7-8 | Android package builds; advanced family feature flags compile independently |
| Y2 Q2<br>2028 Q1 | Release evidence and performance baselines | Cocoa accessibility/DPI fixes | B-127 damage/performance fixtures | PropertyGrid beta; StyledText alpha; provider upgrade checks | Android B-109 core widgets/text/IME | 7-8 | Android lifecycle and IME fixtures pass on Mock/emulator; no shared API drift |
| Y2 Q3<br>2028 Q2 | Pilot intake and risk review | Native backend maintenance | B-128 export and B-129 semantics design | PropertyGrid extensibility; StyledText diagnostics; WebView security spike only | Android B-110 resources/services; iOS remains spike/maintenance | 7-8 | Android resource handle and async proxy semantics are stable |
| Y2 Q4<br>2028 Q3 | Annual gate and capacity rebaseline | Desktop v1 release candidate | B-130 extensions and B-131 migration evidence | PropertyGrid beta; StyledText S11-S13; WebView entry deferred/approved | Android B-111 alpha evidence | 7-8 | Android alpha and Canvas desktop release evidence; expansion work can be cut without harming core |

### Year 3: First production releases and second-platform entry

| Quarter | W0 coordination | W1 desktop | W2 Canvas | W3/W4/W5/W6 advanced | W7/W8/W9 mobile | Parallel slots | Gate |
|---|---|---|---|---|---|---:|---|
| Y3 Q1<br>2028 Q4 | Pilot and release coordination | Cocoa stabilization | Canvas maintenance and bug fixes | PropertyGrid P9-P10; StyledText S14-S16 | Android collections/accessibility; iOS ownership gate | 7-8 | PropertyGrid GA candidate and Android accessibility evidence |
| Y3 Q2<br>2029 Q1 | External pilot review | Desktop regression and SDK updates | Canvas screenshot/accessibility parity | PropertyGrid pilot; StyledText beta; WebView adopter interviews | Android beta and pilots | 7-8 | At least two mobile/advanced-control pilots or dates become experimental |
| Y3 Q3<br>2029 Q2 | Decide independent release claims | Desktop release maintenance | Canvas conformance refresh | PropertyGrid GA; StyledText S17-S18; WebView entry gate | Android GA gate; iOS B-113 host foundation | 7-8 | Android core profile passes; Apple owner and macOS CI confirmed |
| Y3 Q4<br>2029 Q3 | Replan remaining horizon | Desktop maintenance | Canvas maintenance | StyledText GA candidate; WebView W1-W2 spike | iOS B-114 core controls/layout | 7-8 | iOS host can rebuild graph; no platform-specific code in shared reference app |

### Year 4: iOS alpha and WebView decision/entry

| Quarter | W0 coordination | W1 desktop | W2 Canvas | W3/W4/W5/W6 advanced | W7/W9 mobile | Parallel slots | Gate |
|---|---|---|---|---|---|---:|---|
| Y4 Q1<br>2029 Q4 | Security/release review | Desktop maintenance | Canvas mobile-consumer review | WebView W3-W5; advanced-control maintenance | iOS B-114 core and B-115 services | 6-7 | iOS lifecycle/resources/accessibility and WebView policy fixtures pass |
| Y4 Q2<br>2030 Q1 | Cross-platform API audit | Backend updates | Canvas graphics capability review | WebView W6-W8; StyledText maintenance | iOS scene restoration and package alpha | 6-7 | iOS alpha plus WebView secure local fixtures; no GA if policy defaults are ambiguous |
| Y4 Q3<br>2030 Q2 | Pilot and capacity review | Desktop release maintenance | Canvas performance maintenance | WebView W9-W11; security and provider updates | iOS accessibility/device beta preparation | 6-7 | iOS simulator/device and WebView threat model pass |
| Y4 Q4<br>2030 Q3 | Annual gate | Desktop maintenance | Canvas release evidence | WebView W12 alpha; family migration docs | iOS beta preparation | 6-7 | iOS beta candidate and WebView production decision |

### Year 5: Stabilization, pilots, and independent GA decisions

| Quarter | W0 coordination | W1 desktop | W2 Canvas | W3/W4/W5/W6 advanced | W7/W9/W10 mobile | Parallel slots | Gate |
|---|---|---|---|---|---|---:|---|
| Y5 Q1<br>2030 Q4 | Release candidate governance | Desktop LTS maintenance | Canvas LTS maintenance | WebView hardening; provider upgrade drill | iOS pilots and soak tests | 5-6 | No severity-1 lifecycle, security, accessibility, or packaging defects |
| Y5 Q2<br>2031 Q1 | GA evidence review | Desktop LTS | Canvas LTS | WebView GA candidate | iOS GA candidate | 5-6 | Each family/platform can release independently; no bundled failure |
| Y5 Q3<br>2031 Q2 | Support and ownership rotation | Desktop LTS | Canvas LTS | Advanced-controls cross-family soak | Cross-mobile stabilization and tablet profile | 5-6 | Shared reference apps package for desktop, Android, and iOS without target branches |
| Y5 Q4<br>2031 Q3 | Publish annual/GA decision | Desktop LTS | Canvas LTS | Advanced-controls GA only for green families | Mobile profile 1.0 decision | 5-6 | Green manifests, pilots, ownership, support docs, and annual SDK update drill |

## 5. Dependency Graph and Critical Path

```mermaid
graph TD
    CAP[Capacity and ownership gates<br/>B-068 / B-102] --> DESKTOP[Desktop/Cocoa parity<br/>M1-M15]
    CAP --> ADV_RFC[Advanced substrate RFC<br/>B-069/B-070]
    CAP --> MOB_DESIGN[Mobile design tranche<br/>B-132-B-143]
    MOB_DESIGN --> MOB_SPIKE[Dual-host counter spike<br/>B-105]
    MOB_SPIKE --> ANDROID[Android backend<br/>B-107-B-111]
    MOB_SPIKE --> IOS[iOS backend<br/>B-112-B-116]
    ADV_RFC --> PG[PropertyGrid<br/>B-071-B-076]
    ADV_RFC --> ST[StyledText<br/>B-077-B-083]
    ADV_RFC --> WV[WebView entry<br/>B-084-B-090]
    CANVAS[Canvas contract<br/>B-118-B-131] --> WYSIWYG[WYSIWYG and drawing adopters]
    CANVAS --> ANDROID
    CANVAS --> IOS
    DESKTOP --> PG
    PG --> ST
    ST --> WV
    QUALITY[Conformance/docs/CI<br/>B-070/B-100/B-117/B-143] --> PG
    QUALITY --> ST
    QUALITY --> WV
    QUALITY --> ANDROID
    QUALITY --> IOS
```

### Critical-path decisions

1. **Capacity before commitment:** B-068 and B-102 are portfolio gates. If either fails, activate the reduced plan rather than running every lane at partial ownership.
2. **Shared contract before native breadth:** B-069 for advanced controls and B-103/B-134 for mobile must settle lifecycle, capability, operation, and thread semantics before family or platform APIs stabilize.
3. **Dual-host proof before mobile widgets:** B-105 is the mobile disconfirming experiment. Android and iOS implementation rows may not proceed on assumptions that it was “approximately successful.”
4. **Canvas truth before Canvas consumers:** B-119/B-120/B-121 establish whether the current Canvas can be a real contract. Mobile and WYSIWYG consume the result; they do not fork it.
5. **PropertyGrid before StyledText before WebView:** PropertyGrid is the lowest-risk adopter and validates the advanced substrate; StyledText validates provider/FFI patterns; WebView carries the highest security and maintenance risk.
6. **Conformance is continuous:** B-070, B-106, and B-143 are not end-of-program test work. Their fixtures must land beside each contract and block downstream claims when stale.

## 6. Sprint Packaging for Multiple Agents

Use these sprint packages as the default handoff shape. Each package is small enough for one agent and has a clear next consumer.

| Sprint package | Typical duration | Inputs | Output | Next consumer |
|---|---:|---|---|---|
| Contract RFC | 2 weeks | Strategy capability group, current code audit | API sketch, invariants, rejected alternatives, compile fixture | Mock/reference owner |
| Mock/reference slice | 2-3 weeks | Contract RFC | Pure Rust model, Mock behavior, unit/property tests, fixtures | Native backend owner |
| Native backend slice | 2-4 weeks | Mock oracle and backend mapping | One backend implementation, native smoke test, capability notes | Other backend owners and conformance |
| Cross-backend parity slice | 2 weeks | At least two implementations | Shared contract suite, mismatch report, docs update | Integration owner |
| Packaging/provider spike | 1-2 weeks | Contract boundary and provider candidates | Build artifact, dependency/SBOM decision, kill/continue recommendation | Feature owner |
| Example/adoption slice | 1-2 weeks | Stable API and native/Mock behavior | Native + Mock example, migration recipe, user-facing docs | Pilot/release owner |
| Release evidence slice | 1-2 weeks | Completed capability rows | Matrix row, screenshots/logs, performance/accessibility report, release note | Quarterly gate owner |

### Recommended first concurrent wave

Once capacity is approved, start these in parallel:

- **W0:** B-102 capacity evidence and B-144 execution-governance setup.
- **W1:** Cocoa baseline/parity audit from the desktop roadmap.
- **W2:** B-119 Canvas truthfulness audit.
- **W3:** B-069 advanced-control architecture RFC.
- **W4:** B-072 PropertyGrid typed model design, limited to the model package.
- **W5:** B-078 Scintilla/Lexilla provider spike, isolated from public API changes.
- **W7:** B-132 mobile project-layout RFC and B-133 lifecycle design.

Do not start B-108/B-109 Android controls, B-113/B-114 iOS controls, B-074 native PropertyGrid editors, B-079 StyledText implementation, or B-086 WebView implementation in the first wave. Their contracts or providers are not yet gated.

## 7. Reduced Plans and Kill Criteria

| Condition | Immediate action | Continue | Defer/kill |
|---|---|---|---|
| Fewer than required desktop/Cocoa owners | Protect desktop parity and release quality | W1, W2 maintenance, Mock/conformance | New advanced/mobile native breadth |
| B-069 substrate slips two quarters | Freeze family-specific advanced APIs | RFC, Mock models, provider spikes | PropertyGrid/StyledText/WebView native integration |
| B-105 dual-host spike fails | Redesign lifecycle boundary | Mock mobile simulator and research | Android/iOS native widget catalogs |
| B-119/B-121 Canvas renderer gate fails | Narrow Canvas command set or use reference raster/blit | Structural Mock and migration research | Broad native Canvas claims |
| Mobile capacity below two dedicated FTE | Run reduced mobile research plan | B-132-B-143 design, B-105 spike | B-107/B-112 production backends |
| Advanced-controls capacity below four FTE | Use reduced advanced-controls plan | Substrate, PropertyGrid serially, StyledText provider spike | WebView and parallel family breadth |
| A provider becomes unmaintained or unsafe | Re-run provider spike and update manifest | Stable independent families | Affected provider family GA |

## 8. Operating Review Outputs

Every monthly review publishes:

- Active rows and their owners.
- Rows blocked by a dependency, with the exact blocking ID.
- Shared files with active claims and collision risk.
- Capacity by lane, including double-counted people.
- Capability rows that changed from `blocked` to `active`, `pass`, `fail`, `unsupported`, or `deferred`.
- Native evidence artifacts produced and missing.
- New risks, kill criteria, and decisions that affect the next quarter.

Every quarterly gate publishes a short decision record:

```text
Quarter:
Active lanes:
Capacity decision: continue / reduce / pivot / stop
Passed gates:
Failed or blocked gates:
Rows promoted:
Rows deferred:
Shared-contract changes:
Native evidence:
Next-quarter concurrency limit:
```

The planning owner updates this document, the relevant strategy, and `docs/backlog.md` together. A horizon change without a backlog dependency update is incomplete.

## 9. Sources and Backlog Crosswalk

| Program | Strategy | Backlog | Test source |
|---|---|---|---|
| Desktop v1 | `prd.md`, `docs/product-improvements-roadmap.md` | M1-M16 and current desktop rows | `docs/test-plan.md`, `docs/testing-matrix.md` |
| Canvas | `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` | B-118-B-131 | Canvas section of `docs/test-plan.md` |
| Advanced controls | `docs/advanced-controls-five-year-plan.md` | B-067-B-100 | `docs/advanced-controls-test-plan.md` |
| Mobile | `docs/mobile-platform-five-year-plan.md` | B-101-B-117 and B-132-B-143 | `docs/test-plan.md`, planned mobile matrix |

Backlog IDs remain the execution source of truth. This plan supplies sequencing and concurrency boundaries; it does not authorize an agent to bypass the claiming rules or edit a file owned by another active lane.
