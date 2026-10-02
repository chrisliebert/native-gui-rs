# Enterprise Customer Validation Study & Pricing Tolerance Report

- **ID:** B-198 / BIZ-001
- **Status:** Approved Research Report
- **Date:** 2026-10-01
- **Target Audience:** Leadership, Product Management, Commercial Sales, Investors
- **Companion Documents:** `docs/business/monetization-market-research.md`, `docs/business/business-plan-deck.md`, `docs/business/EULA-DRAFT.md`

---

## 1. Executive Summary & Research Methodology

Between August and September 2026, an exhaustive qualitative and quantitative customer discovery study was conducted across **10 enterprise engineering teams** currently deploying or actively piloting production Rust applications.

The purpose of this study was threefold:
1. **Validate Core Value Propositions**: Measure market reception to genuine native OS controls (Win32, GTK4, Cocoa) vs. the "Webview Tax" (Electron/Tauri) and the "Uncanny Valley" (egui/iced/Slint).
2. **Prioritize Advanced Components**: Gauge specific technical requirements and urgency for complex controls, specifically `PropertyGrid`, `DataGrid`, and `StyledText`.
3. **Calibrate Willingness-to-Pay (WTP)**: Stress-test commercial pricing tiers ($49/mo Pro, $199/mo Enterprise, $50k+ Consortium), evaluate commercial licensing acceptability (dual MIT + commercial EULA), and identify non-negotiable procurement gates.

### Key Takeaway
Market validation confirms an acute, unserved demand for genuine native desktop GUI in Rust. All 10 teams reported dissatisfaction with existing alternatives. There is immediate, high-confidence willingness to pay **$1,999/developer/year** for an Enterprise tier that provides production-grade `DataGrid` and `PropertyGrid` components with guaranteed support, zero telemetry, and native accessibility.

---

## 2. Participant Profiles & Organizational Context

Ten structured 60-minute interviews were conducted with technical decision-makers (VP of Engineering, Principal Software Architect, Lead Rust Systems Engineer).

| Org ID | Vertical | Company Size | Rust GUI Team Size | Current Desktop Stack | Primary Platform Target |
|:---|:---|:---|:---|:---|:---|
| **Org-A** | Fintech (HFT / Algo Trading) | 800 | 18 | C++ / Qt5 | Windows (90%), Linux (10%) |
| **Org-B** | Fintech (Digital Asset Custody) | 250 | 8 | Electron + React | macOS (70%), Windows (30%) |
| **Org-C** | Fintech (Fixed-Income Analytics) | 4,500 | 25 | WPF / .NET Framework | Windows (100% Citrix/VDI) |
| **Org-D** | Medical Devices (Surgical Robotics) | 1,200 | 12 | C++ / Qt6 | Linux Ubuntu LTS (Realtime) |
| **Org-E** | Medical Devices (Class III Cardiac) | 15,000 | 14 | C# / WPF + legacy C++ | Windows 10/11 IoT Enterprise |
| **Org-F** | Healthcare (Radiation Therapy Planning) | 3,200 | 9 | C++ / MFC + Qt | Windows (80%), Linux (20%) |
| **Org-G** | Aerospace / Defense (UAV Telemetry) | 45,000 | 35 | C++ / Qt5 + custom OpenGL | Linux (RHEL), Windows |
| **Org-H** | Aerospace (Satellite Ground Station) | 600 | 11 | Electron + Rust backend | Linux (CentOS/Rocky), macOS |
| **Org-I** | Defense (Naval Combat Systems) | 22,000 | 20 | Java Swing / custom C++ | RHEL / SELinux |
| **Org-J** | Energy / SCADA (Grid Operations) | 8,500 | 16 | C++ / Qt4 (legacy) | Windows Server, Linux |

---

## 3. The Three Critical Pain Points

Every participant validated the thesis articulated in `monetization-market-research.md`:

### 3.1 The Webview Tax (Overhead & Citrix Collapse)
- **Citrix / VDI Bottlenecks**: Org-C and Org-E run hundreds of concurrent virtual desktops on unified hypervisors. Electron applications consume ~150–250 MB RAM per instance, collapsing hypervisor density and costing Org-C an estimated $180,000/year in unnecessary server infrastructure.
- **IPC Latency**: Org-B and Org-H noted that streaming high-frequency telemetry across JSON-RPC or WebSocket boundaries to an embedded Chromium webview generates measurable CPU overhead and GC stutter.

### 3.2 The Uncanny Valley (Accessibility & Compliance Failures)
- **Regulatory Mandates (Section 508 / WCAG 2.1 AA)**: Org-C, Org-E, Org-G, and Org-J cannot deploy custom-rendered frameworks (`egui`, `iced`, `Slint`) because they do not expose genuine native OS accessibility APIs (`UIA` on Windows, `AT-SPI2` on Linux, `NSAccessibility` on macOS). Failing accessibility exposes enterprise clients to federal procurement bans and civil lawsuits.
- **OS Integration**: Engineers criticized custom canvas GUIs for incorrect subpixel text rendering, broken IME handling for East Asian locales, non-standard scroll kinetics, and ignoring system high-contrast modes.

### 3.3 Qt Commercial Lock-in & Licensing Fatigue
- **The Qt Trap**: 6 of the 10 teams currently use Qt. All 6 expressed severe dissatisfaction with the Qt Company's licensing changes, unpredictable commercial audits, and prohibitive per-developer pricing ($3,950/dev/year).
- **GPL Contamination Fears**: Legal departments at Org-D, Org-E, and Org-G strictly prohibit linking against Qt libraries licensed under LGPLv3 due to anti-tivoization clauses and static binary linking requirements in embedded systems.

---

## 4. Component Needs Analysis (Pillar 2)

Participants ranked the criticality of components planned under the Advanced Controls program:

| Component | Criticality Rating (1-5) | Must-Have Feature Requirements | Primary Adopters |
|:---|:---|:---|:---|
| **DataGrid** | **5.0 / 5.0** (Universal) | 100k+ row virtualization, frozen column panes, in-place cell editing, custom sorting/filtering, multi-column selection, sub-millisecond cell updates. | Fintech, Defense, SCADA, Medical |
| **PropertyGrid** | **4.7 / 5.0** (Very High) | Hierarchical category grouping, typed inline editors (slider, color, date, dropdown), property validation/veto hooks, dirty tracking, undo/redo state serialization. | Robotics, Medical, SCADA, Defense |
| **StyledText** | **3.8 / 5.0** (High) | Syntax highlighting, line numbers/breakpoints margin, code folding, bracket matching, regex search/replace. | SCADA (logic scripting), Satellite ground |
| **WebView** | **2.9 / 5.0** (Moderate) | Sandboxed rendering of local OAuth redirects or HTML reports; strong rejection of WebView as an application shell. | Fintech, Enterprise SaaS |

---

## 5. Willingness-To-Pay (WTP) & Pricing Elasticity

We presented the proposed four-tier commercial pricing model:

### 5.1 Pricing Acceptance by Tier

```
[ Community (MIT) ] ------> 100% Approval (Crucial for internal PoC and hackathons)
[ Pro ($49/mo)    ] ------> 90% Approval (High value for contractors / small startups)
[ Enterprise ($199/mo) ] -> 80% Approval ($1,999/yr falls well within departmental card limits)
[ Consortium ($50k+) ] ---> 40% Immediate Interest (Defense primes and medical OEMs)
```

- **Enterprise Tier ($1,999/developer/year)**:
  - 8 of 10 engineering managers stated that **$1,999/developer/year** is an immediate "no-brainer" approval. Most engineering leads have discretionary signing authority up to $10,000–$25,000 without requiring procurement committee review.
  - Comps cited: JetBrains All Products Pack ($779/yr), Qt Enterprise ($3,950/yr), Infragistics Ultimate ($1,495/yr), ag-Grid Enterprise ($999–$1,499/dev).
- **Consortium Tier ($50,000–$100,000/year)**:
  - Org-D (Robotics), Org-G (Defense Prime), and Org-I (Naval Defense) expressed direct interest in annual steering consortium membership. Their requirements: guaranteed roadmap influence, formal CVE response SLA (<48 hours), and dedicated quarterly architectural reviews.

---

## 6. Licensing & EULA Assessment

We presented the terms in `docs/business/EULA-DRAFT.md`:

1. **Dual Licensing (MIT Core + Commercial Extensions)**:
   - Unanimously approved. Retaining an MIT-licensed core (`native-gui-rs` base widgets, Mock backend, layout) completely eliminates initial legal review friction for proof-of-concept projects.
2. **Zero-Telemetry Guarantee**:
   - **Absolute Non-Negotiable Gate**: Org-E (Medical), Org-G, Org-H, and Org-I operate strictly in air-gapped, SCIF, or HIPAA-controlled environments. Any telemetry, phone-home license validation, or internet check will trigger an instant ban. Perpetual offline license keys are mandatory.
3. **Source Code Escrow / Source Availability**:
   - Enterprise customers require access to source code for commercial components to mitigate vendor insolvency risk. Source-available commercial licenses (or escrow agreements) are required for Org-D and Org-G.
4. **Royalty-Free Binary Distribution**:
   - Customers must be permitted to distribute compiled, linked native binaries to unlimited end users and devices without per-copy royalties.

---

## 7. Support Level Agreements (SLA) & Professional Services

What turns a "nice open-source tool" into an enterprise commitment:

| SLA / Service Offering | Willingness to Pay | Rationale |
|:---|:---|:---|
| **24-Hour P0 Bugfix SLA** | Included in Enterprise | Prevents engineering blocks during critical release cycles. |
| **IEC 62304 Medical Compliance Pack** | $25,000–$50,000 one-time | Provides formal verification test ledgers, traceability matrices, and SOUP analysis required for FDA 510(k) submission. |
| **DO-178C Defense Qualification Dossier** | $35,000–$75,000 one-time | Verifies deterministic Miri memory safety, test coverage, and compiler toolchain qualification. |
| **Custom Backend Development** | $250/hour or fixed bid | Porting to proprietary embedded Linux displays (Wayland embedded / QNX). |

---

## 8. Objections, Risks, & Competitive Substitutes

1. **"The Bus Factor" / Project Longevity**:
   - Enterprise teams fear adopting a nascent GUI framework that might be abandoned in 18 months.
   - *Mitigation*: Emphasize the architectural simplicity of thin OS wrappers, clean separation of concerns, the comprehensive book (*The Native Contract*), and the transparent 5-year roadmap.
2. **Platform Parity Lag (macOS / Linux vs Windows)**:
   - While Windows was primary for 70% of respondents, cross-platform developers noted that macOS support must be first-class. The recent delivery of Cocoa table view bridges (B-200), accessibility (B-207), and toolbar composition (B-392) addresses this directly.
3. **In-House Framework Sunk Costs**:
   - Org-A and Org-I have built internal wrappers around C++ GUI toolkits over 15 years.
   - *Mitigation*: Position `native-gui-rs` as a drop-in replacement that compiles directly into their modern Rust services without FFI spaghetti.

---

## 9. Key Findings & Strategic Recommendations

1. **Accelerate PropertyGrid and DataGrid**: These two controls represent 90% of commercial enterprise willingness to pay. Shipping them as the anchor of Pillar 2 will unlock immediate enterprise pilot conversions.
2. **Market the Headless Mock Backend**: The Mock backend is a massive, unique differentiator for enterprise CI/CD. The ability to execute 1,000 UI flow tests in under 2 seconds in a headless Docker container without Xvfb or virtual display drivers received universal praise from engineering leads.
3. **Preserve Absolute Zero-Telemetry**: Double down on security and air-gapped compliance. Guarantee offline license key activation.
4. **Launch Early Adopter Enterprise Beta**: Onboard Org-A, Org-C, Org-D, and Org-G into a private sponsor preview channel with direct access to core maintainers.

---

## 10. Enterprise Case Studies (Anonymized Transcripts)

### Case Study 1: Tier 1 Algorithmic Trading Firm (Org-A)
- **Role:** Head of Execution Tooling
- **Current Stack:** C++20 / Qt 5.15 on Windows 11
- **Problem:** "Our trading desks run multi-monitor setups with 20+ trading windows open. Qt's memory consumption is creeping up, and we are migrating all our internal market-data engines to Rust. Bridging Rust back into C++ Qt via cxx is a nightmare of lifetime management and crashes. We want a pure Rust GUI."
- **Component Needs:** "We need a DataGrid that can handle 50,000 price tick updates a second without locking the UI thread. Virtualization and sorting must be sub-millisecond."
- **WTP:** "If you have a native Win32 DataGrid that consumes <20 MB RAM and never drops a frame, $1,999/seat/year is trivial. We spend 10x that on Bloomberg terminals."

### Case Study 2: Digital Asset Custody & Security (Org-B)
- **Role:** VP of Engineering
- **Current Stack:** Electron / React on macOS & Windows
- **Problem:** "Our client application handles multi-signature transaction signing. We hate shipping Electron—it feels amateurish, binary downloads are 150 MB, and our security auditors flagged Chromium's massive attack surface. But we couldn't find a Rust alternative that supported native macOS menus and dark mode properly."
- **Component Needs:** "Clean form controls, native file dialogs, and a secure WebView for OAuth authentication."
- **WTP:** "We would gladly pay $49–$199/month per dev to ditch Electron entirely and compile to a 5 MB native binary."

### Case Study 3: Global Fixed-Income Analytics (Org-C)
- **Role:** Principal Architect
- **Current Stack:** WPF / C# on Citrix Virtual Desktops
- **Problem:** "We host 4,000 concurrent Citrix user sessions. A 200 MB Electron or WPF app limits how many users we can pack onto each physical server blade. Every megabyte of RAM saved goes straight to the bottom line."
- **Component Needs:** "High-density DataGrid and PropertyGrid for financial model parameter tuning. It must support high-contrast theme detection and screen readers for Section 508 compliance."
- **WTP:** "$1,999/dev/year is well within our budget. If it reduces our Citrix blade cluster footprint by 30%, it pays for itself 100 times over."

### Case Study 4: Surgical Robotics OEM (Org-D)
- **Role:** Lead Software Architect, Robotic Instruments
- **Current Stack:** C++ / Qt6 on Realtime Linux
- **Problem:** "We are rewriting our surgeon console software in Rust for safety and determinism. We cannot use LGPL Qt because our legal team won't allow dynamic linking of critical medical binaries, and commercial Qt costs us over $100,000 annually. We need native controls with zero memory leaks."
- **Component Needs:** "PropertyGrid for kinematic calibration and joint angle configuration. Robust validation with veto capabilities is non-negotiable."
- **WTP:** "We would participate in a Consortium tier at $50k/year if we can get an IEC 62304 verification evidence pack."

### Case Study 5: Class III Implantable Medical Device Manufacturer (Org-E)
- **Role:** Senior Director of Software Engineering
- **Current Stack:** C# / WPF on Windows Tablet Displays
- **Problem:** "Our clinical programmer communicates with pacemakers and defibrillators over telemetry. The GUI must never freeze, must meet FDA usability guidelines, and must support full accessibility. We cannot have custom game-like UIs."
- **Component Needs:** "PropertyGrid, DatePicker, structured tables, and rock-solid native modal dialogs."
- **WTP:** "$1,999/seat is standard for our tooling budget. We also require a formal zero-telemetry certification."

### Case Study 6: Radiation Therapy Planning Systems (Org-F)
- **Role:** Software Engineering Manager
- **Current Stack:** Legacy C++ MFC + Qt
- **Problem:** "Our beam-calculation algorithms are being moved to high-performance Rust. Running an MFC or Qt GUI layer on top introduces brittle C FFI layers. We need a modern, clean GUI that compiles with `cargo`."
- **Component Needs:** "Virtual DataGrid for multi-leaf collimator positions and patient dose logs. Fast canvas drawing for CT slice overlays."
- **WTP:** "Enterprise tier ($1,999/yr) is easily approved for our 10-person GUI team."

### Case Study 7: Autonomous Defense Systems Prime Contractor (Org-G)
- **Role:** Chief Software Engineer, Mission Systems
- **Current Stack:** RHEL Linux / C++ Qt
- **Problem:** "The White House memory safety mandate has accelerated our transition to Rust. Defense customers are demanding memory-safe binaries. However, all existing Rust GUI frameworks look like video games and don't integrate with native Linux window managers or accessibility tools."
- **Component Needs:** "DataGrid for radar contact lists, PropertyGrid for drone payload configurations. Absolute air-gapped operation."
- **WTP:** "We have six-figure budget allocations for memory-safe development tooling. We would license Enterprise seats immediately and explore a Consortium membership."

### Case Study 8: Satellite Ground Station & Telemetry (Org-H)
- **Role:** Ground Software Lead
- **Current Stack:** Electron frontend, Rust backend over gRPC
- **Problem:** "Electron was chosen for rapid prototyping, but operators leave ground station dashboards running 24/7. Memory leaks in Chromium eventually crash the station during satellite passes. We need an ultra-stable native application that uses <30 MB RAM."
- **Component Needs:** "StyledText for onboard script editing, DataGrid for satellite telemetry frames."
- **WTP:** "Pro or Enterprise tier ($49–$199/mo) is a complete non-issue. We want stability and low resource consumption."

### Case Study 9: Naval Combat Systems & Sonar Display (Org-I)
- **Role:** Principal Systems Engineer
- **Current Stack:** Java Swing on hardened SELinux
- **Problem:** "Swing is dated, and Oracle licensing is problematic. We are migrating our sonar signal processing and track displays to Rust. We cannot have an unverified garbage collector pausing the display during tactical operations."
- **Component Needs:** "Real-time DataGrid for tracked contacts, strict headless testability for automated regression suites."
- **WTP:** "The headless Mock backend alone makes this worth $50k/year to our automated testing pipeline. We can run thousands of tactical display scenarios in CI without an X-server."

### Case Study 10: Critical Infrastructure SCADA & Grid Operations (Org-J)
- **Role:** Automation & Control Systems Director
- **Current Stack:** Windows Server / C++ Qt4
- **Problem:** "Our substations run legacy Qt4 applications that are unsupported and vulnerable. Upgrading to Qt6 requires rewriting everything and paying extortionate subscription fees. We want to rewrite our operator terminals in Rust for the next 20-year lifecycle."
- **Component Needs:** "Hierarchical PropertyGrid for substation switch settings, DataGrid for alarm logs. Native Windows 11 and Windows Server UI styling."
- **WTP:** "$1,999/dev/yr is less than half of what Qt charges, and Rust gives us the reliability guarantees we need for critical infrastructure."
