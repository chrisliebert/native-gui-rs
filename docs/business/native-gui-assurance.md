# Native GUI Assurance: Offer and Commercial Boundaries

**Status:** Proposed service offering, prepared 2026-10-03 UTC. This document
defines an offer; it does not establish an operating support service, approved
pricing, staffing, or a contractual SLA.

**Positioning:** The library is MIT. The partnership is commercial.

**Founder and commercial contact:** Chris Liebert,
[Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues).
Inquiry availability does not imply an active SLA or an accepted engagement.

**Customer promise:** Keep ownership of your desktop application. Buy scoped
engineering help to evaluate, ship, and maintain it.

Related deliverables:
- [Marketing content kit](native-gui-assurance-marketing-kit.md): website, pricing-page,
  launch, email, social, FAQ, and procurement copy.
- [Sales and launch playbook](native-gui-assurance-sales-playbook.md): discovery,
  proposals, delivery handoff, measurement, and publication gates.
- [Founder business plan](native-gui-assurance-business-plan.md): pricing economics,
  capacity, business setup, sales operations, and founder-led launch.
- [Donations and sponsorship](donations-and-sponsorship.md): voluntary project
  support, verified-account setup, and supporter copy.

## 1. What customers buy

Native GUI Assurance is a proposed commercial support and engineering service for teams
building desktop applications with Native GUI. The value is accountable assistance:
named contacts, agreed coverage, reproducible issue investigation, and delivery
against written scope. Customers do not buy permission to use native-gui.

The shared Rust API maps to native Windows, Linux, and macOS backends, with a
headless Mock backend for deterministic application-flow tests. Coverage is
capability-specific. Consult the [testing matrix](../quality/testing-matrix.md),
[claim-to-evidence ledger](../quality/claim-evidence-ledger.md), and
[widget reference](../reference/widget-reference.md); a service contract does not
turn a missing capability into a supported one.

### Best-fit customers

- Engineering teams shipping internal desktop tools or customer-facing products.
- Teams evaluating a migration from another desktop stack.
- Organizations needing a defined escalation path rather than best-effort
  community help.
- Product teams with a concrete platform gap they can fund upstream.

Assurance is not a substitute for application ownership, an internal QA function,
legal advice, or certification. Do not target safety-critical or regulated
workloads with blanket suitability promises.

## 2. Commercial structure

Use organization/project-scoped service agreements, not per-developer
permission-to-use licenses. State the number of covered applications, contacts,
environments, hours, and deliverables in the order form.

| Offer | Buying trigger | Proposed deliverables | Commercial model |
|---|---|---|---|
| **Assurance Readiness Review** | "Ca Native GUI meet our release requirements?" | Requirements workshop; version/platform/capability assessment; prioritized risk register; written adoption or remediation recommendation | One-time, fixed-scope quote |
| **Assurance Team** | "We need an escalation path while building." | Covered issue intake; reproduction and triage; scheduled engineering guidance; agreed status updates | Recurring service quote with defined capacity |
| **Assurance Release** | "We need help validating and maintaining a shipping app." | Team services plus an agreed release-validation plan, migration review, and scoped backport assessment | Recurring service quote; release work separately bounded |
| **Sponsored Engineering** | "We need a specific capability delivered." | Feasibility assessment; design; implementation; tests; documentation; milestone acceptance evidence | Separately quoted project or reserved engineering capacity |

Readiness is an entry engagement, not a mandatory prerequisite for Team. Release
includes Team within its agreed scope; Sponsored Engineering can stand alone.
Customers should not have to buy every offer to obtain help.

### Pricing policy

Public launch pricing is **quote-based** until staffing, costs, demand, and legal
terms are approved. There are no approved dollar prices in this suite.

A quote identifies:
- Currency, taxes, payment schedule, service term, renewal and cancellation rules.
- Applications, authorized support contacts, native-gui versions, OS versions,
  architectures, and third-party runtime versions covered.
- Included engineering hours or issue limits, meeting cadence, and overage policy.
- Whether unused capacity expires or carries over.
- Deliverables, acceptance criteria, and any separately priced development.
- Coverage calendar, response commitments, exclusions, and escalation contacts.

Do not offer "unlimited support," "all platforms," or an LTS subscription until
the capacity and maintenance policy exist. A maintenance agreement names exact
versions and dates; it is not a promise to support every old release forever.

## 3. What stays free

The [MIT license](../../LICENSE) continues to govern the public core. Customers
may use it commercially, modify it, and distribute it subject to its terms
without an Assurance subscription. Required copyright and permission notices
must be preserved.

- No Assurance seat license is required to develop or ship an application.
- No Assurance runtime activation, royalty, or subscription check is required
  to use the MIT core.
- Existing public widgets, backends, examples, and editor code are not
  retroactively paywalled.
- Ending an Assurance service subscription does not terminate MIT rights.
- Buying support does not grant ownership of community work or an exclusive
  right to a roadmap feature.

Dependency, toolkit, system-art, font, and trademark terms remain separate.
MIT licensing of Native GUI is not a representation that every shipped dependency or
OS-provided asset is MIT. Any future proprietary product needs a separate,
explicit license and is not implicitly included in Assurance.

The [commercial software EULA draft](EULA-DRAFT.md) is not the Assurance service
agreement. Assurance requires a services contract and statement of work.

## 4. Coverage and support commitments

Before signing, agree on one coverage record:

| Field | Required detail |
|---|---|
| Application | Named product, repository/access arrangement, and project owner |
| Software | Exact native-gui release or commit, enabled features, toolchain |
| Environments | OS versions, CPU architectures, GTK/runtime versions where relevant |
| Capabilities | Covered widgets and workflows; known gaps and exclusions |
| Contact | Customer's authorized contacts and provider's accountable contact |
| Capacity | Included hours/issue limits, reserved capacity, and overage approval |
| Calendar | Time zone, working days, hours, holidays, and coverage start date |
| Response | Written initial-response target by severity; clock and escalation rules |
| Delivery | Update cadence, artifacts, acceptance, and change-control procedure |

An **initial response** is a human acknowledgment that assigns an owner and
states the next investigation step. It is not an automated receipt, a guaranteed
workaround, or a resolution.

Define when the response clock starts, how non-covered-hour submissions are
handled, and how waits for customer information affect later milestones. Intake
completeness must not become an undefined loophole in the response commitment.

### Severity vocabulary for contract drafting

| Severity | Working definition | Handling to agree |
|---|---|---|
| S1 Critical | A covered production workflow is unavailable with no viable workaround | Named escalation path and update cadence |
| S2 High | A covered critical workflow is impaired, with limited workaround | Investigation priority and next-update time |
| S3 Normal | Non-critical defect or development question | Scheduled triage and assistance |
| S4 Planning | Advice, optimization, or new feature request | Guidance session or separate project scoping |

No numeric response time is approved by this document. A fix date requires
technical assessment. If an issue cannot be resolved within scope, explicitly
report the blocker, workaround options, and proposed change order.

### Exclusions unless expressly contracted

- 24/7 incident coverage, guaranteed bug-fix deadlines, or guaranteed uptime.
- Full application QA, certification, regulatory approval, or legal clearance.
- Unsupported host platforms, OS versions, and unimplemented capabilities.
- Arbitrary third-party integrations or maintaining customer forks indefinitely.
- Code signing credentials, store accounts, or distribution approvals.
- New feature development hidden inside a support ticket.

## 5. Sponsored work and ownership

Default sponsored-library work is intended for upstream publication under MIT,
subject to technical review and contributor rights. A proposal specifies what is
published, what remains customer-confidential, and when disclosure is allowed.
Do not imply that upstream acceptance is guaranteed before maintainer review.

Each project separates:
1. Existing project and dependency IP.
2. New upstream library changes.
3. Customer-specific integration code and confidential materials.
4. Tests, documentation, and other delivery artifacts.

Counsel must approve ownership and licensing clauses. Funding does not
automatically transfer copyright or grant exclusivity. Roadmap priority means
agreed capacity for scoped work, not veto power over community development.

## 6. Evidence and responsible claims

The service can help assemble versioned test results, known-gap lists, and
release recommendations. It cannot certify behavior that was not tested.

- Mock tests provide headless application-flow evidence, not native-rendering
  or screen-reader certification.
- Native coverage is bounded by the documented OS, architecture, and workflows.
- Accessibility assistance is scoped assessment and remediation, not an
  automatic WCAG, Section 508, or medical-device certification.
- A license inventory is a technical artifact, not a legal opinion.
- Benchmarks require a named workload, version, platform, and methodology.

No customer logos, testimonials, case-study results, security certifications,
or financial ROI claims are authorized by this document.

## 7. Data handling and procurement

Request the smallest reproducible example first. Do not request production
credentials, signing keys, personal data, or full proprietary repositories when
a sanitized reproduction is sufficient.

Agree in writing on confidentiality, authorized access, approved support tools,
storage location, retention/deletion, and subcontractor access. Do not send
customer code to external AI or other third-party services without express
authorization and applicable contractual protections.

Offline or restricted-network engagements need an approved delivery procedure.
Do not claim ITAR eligibility, FIPS compliance, US-person-only staffing, source
escrow, or zero-telemetry certification without the supporting arrangements.

## 8. Approval and launch

The [sales playbook](native-gui-assurance-sales-playbook.md#publication-gates) owns the
publication gates. Until those gates pass, use the exploratory marketing variants
and quote-based pricing. A document describing an offer is not proof that the
offer is staffed or available.
