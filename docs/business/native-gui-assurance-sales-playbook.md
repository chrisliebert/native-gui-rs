# Native GUI Assurance: Sales and Launch Playbook

**Status:** Internal planning, 2026-10-03 UTC. No approved prices, booked capacity,
customer results, or live SLA are asserted.

**Owner/contact:** Chris Liebert,
[Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues).
Use the [founder operating plan](native-gui-assurance-business-plan.md) for business
setup and capacity, and the [donations runbook](donations-and-sponsorship.md)
for voluntary support that does not create service entitlements.

Use the [offer definition](native-gui-assurance.md) for scope and licensing boundaries,
and the [marketing kit](native-gui-assurance-marketing-kit.md) for customer-facing copy.
These documents take precedence over older proposed software-subscription tiers
when describing Assurance.

## 1. Sales narrative

**Opening:** "What must your next desktop release do, on which environments,
and where does your team need help?"

**Value:** "We can assess whether a scoped native-gui engagement fits those requirements,
then agree on coverage, engineering capacity, and deliverables."

**Licensing:** "The MIT core is independent of the service. You do not need our
permission or a subscription to use it commercially."

**Close:** "The next step is a coverage discussion, not a software-license audit."

Do not sell fear of litigation, imply a customer is noncompliant without evidence,
or make service fees sound necessary to ship legally.

## 2. Discovery agenda

A proposed 30-minute conversation:

1. **5 minutes: product and release.** Users, essential workflows, release stage,
   desired timeline, consequences of a blocked workflow.
2. **10 minutes: technical fit.** OS versions, architectures, controls, packaging,
   accessibility requirements, current stack, native-gui version/features, known gaps.
3. **10 minutes: assistance.** Assessment vs. support vs. new development;
   customer engineering ownership; covered contacts and desired coverage hours.
4. **5 minutes: procurement and next step.** Budget process, confidentiality,
   data restrictions, decision owner, feasibility review or scoped proposal.

### Qualification record

| Field | Capture |
|---|---|
| Problem | Specific release requirement or reproducible issue |
| Environment | Versions, architectures, runtimes, enabled features |
| Evidence | What is verified, unknown, or currently unsupported |
| Assistance | Readiness / Team / Release / Sponsored Engineering |
| Buyer | Technical owner, budget owner, procurement steps |
| Constraints | Timeline, coverage hours, confidentiality, regulated requirements |
| Fit | Feasible now / paid discovery needed / defer / decline |
| Next step | Named owner, agreed action, date |

Acceptable next steps include "not a fit." Decline or rescope requests requiring
unsupported certifications, unstaffed coverage, impossible deadlines, or
capabilities that cannot be delivered responsibly.

## 3. Objection handling

| Objection | Suggested response |
|---|---|
| "Why pay if native-gui is MIT?" | "You do not have to. Assurance is for teams that want scoped engineering help and an agreed service path, not additional permission." |
| "Can we just use community support?" | "Yes. Community help is best-effort. A service agreement defines coverage and commitments if your team needs them." |
| "Will you fix every bug?" | "No blanket guarantee. We agree on investigation scope and report feasibility, workarounds, and any separately scoped development." |
| "Is every widget covered on all three OSes?" | "No subscription creates parity. We compare your workflows with current evidence and name covered environments." |
| "Is this vendor lock-in?" | "Your MIT rights continue without the service. Delivery artifacts and exit arrangements are specified in your agreement." |
| "Does this make our app compliant?" | "No. We can discuss scoped evidence and remediation, but certification and legal determinations require appropriate specialists." |
| "We cannot share source." | "Start with a sanitized reproduction. If more access is needed, agree on confidentiality and approved handling before sharing." |
| "Can we get an air-gapped service?" | "We must assess the approved workflow and staffing first; this is not a default capability claim." |
| "We need a missing feature next month." | "First assess feasibility and capacity. If viable, define a separate project with milestones rather than promising it through support." |
| "Can a sponsored feature be exclusive?" | "The default is upstream MIT library work. Any customer-specific ownership or confidentiality terms need separate review." |
| "What if we cancel?" | "MIT rights remain. Service end dates, remaining deliverables, handoff, and retention follow the contract." |
| "Why not another framework?" | "Choose based on your workflows. Compare native-control requirements, evidence, and integration costs; we do not claim every alternative is unsuitable." |

## 4. Proposal template

**Title:** Native GUI Assurance proposal for [customer/application].

**Document status:** Nonbinding proposal until executed by authorized parties.

1. **Business objective:** [Required outcome and why it matters].
2. **Technical baseline:** [native-gui version/commit, features, toolchain, environments].
3. **Service selection:** [Readiness / Team / Release / Sponsored Engineering].
4. **Covered scope:** [Applications, workflows, contacts, issue/capacity limits].
5. **Known exclusions:** [Capability gaps, unsupported environments, other limits].
6. **Deliverables:** [Artifact, owner, due date, and acceptance criteria for each].
7. **Coverage and response:** [Time zone, calendar, approved severity targets,
   clock rules, escalation and update cadence].
8. **Dependencies:** [Customer reproductions, access, hardware, third-party
   approvals, assumptions].
9. **Commercial terms:** [Currency, taxes, fees, payment schedule, term,
   renewal/cancellation, unused capacity, overages].
10. **Change control:** [Who approves added work and how the price/schedule change].
11. **IP and publication:** [Existing IP, upstream MIT work, customer integration,
    confidentiality, approved publication timing].
12. **Data handling:** [Access, approved tools, location, retention/deletion,
    subcontractors].
13. **Exit and handoff:** [Outstanding work, records, access revocation, deletion].
14. **Legal review:** [Services agreement, warranty/liability provisions, governing
    law, signature authority].

No proposal should contain an unapproved dollar amount, numeric SLA, certification,
or live-service claim copied from an older strategy document.

## 5. Delivery and renewal

### Onboarding

- Confirm signed scope, payment conditions, service start, and available capacity.
- Introduce accountable contacts and verify the actual intake/escalation channel.
- Record the coverage matrix and known gaps; establish severity handling.
- Agree on data access before receiving confidential material.
- Schedule the first guidance session or readiness workshop.

### Issue update template

**Issue:** [Identifier and customer impact].
**Coverage:** [Covered / outside scope / needs clarification, with reason].
**Reproduction:** [Environment, steps, observed result, missing information].
**Owner and severity:** [Assigned owner and agreed severity].
**Next action:** [Investigation, workaround assessment, or project scoping].
**Next update:** [Agreed date/time and time zone].
**Blockers:** [Explicit dependencies; no implied fix date].

### Readiness/release report outline

1. Versions, environments, workflows, and checks included.
2. Evidence produced, with reproducible commands/artifact locations.
3. Checks not run and reasons.
4. Known defects, capability gaps, impact, and workarounds.
5. Recommendation and remediation priorities.
6. Customer-owned next steps and separately scoped work.

### Renewal discussion

Review assistance delivered, remaining risks, upcoming releases, and capacity
used. Renew based on continuing need, not threatened loss of MIT rights.
Document renewal consent and changed coverage. If the customer exits, complete
contractual handoff and data handling.

## 6. Campaign plan

Dates are relative to approved launch, not a promised calendar.

| Phase | Content/action | Purpose | Gate |
|---|---|---|---|
| Discovery | Exploratory page, targeted outreach, community feedback | Learn coverage needs and buying process | Working contact channel and reviewed privacy handling |
| Pre-launch | Offer review, capacity costing, sample sanitized readiness report | Test delivery feasibility | Named delivery owner and approved contract |
| Launch week | Assurance page, pricing page, FAQ, announcement article, LinkedIn/X | Explain service value and MIT boundary | All publication gates passed |
| Week 2 | Technical walkthrough: from workflow requirements to coverage plan | Demonstrate the assessment approach | Label illustrative data; no invented customer results |
| Week 3 | Sponsored-engineering explainer and procurement brief | Qualify bounded capability projects | Reviewed ownership and publication process |
| Week 4 | Answer real objections; review funnel and delivery capacity | Refine fit and avoid overselling | Permission for quotations; capacity review |

Use public examples rather than confidential customer work for demos. Do not
present a fabricated sample report as a completed paid engagement.

## 7. Measurement

Set targets only after establishing a baseline. No numeric conversion targets
or validated customer demand are asserted here.

| Metric | Definition | Decision it informs |
|---|---|---|
| Qualified inquiries | Unique inquiries with a concrete application, environment, and assistance need | Audience fit |
| Discovery completion | Completed discovery conversations / booked conversations | Scheduling and message clarity |
| Proposal conversion | Signed engagements / proposals delivered within a stated cohort window | Offer and pricing fit |
| Discovery-to-sign time | Elapsed days for signed engagements; report unsold pipeline separately | Procurement friction |
| Response attainment | Covered cases meeting signed initial-response targets / eligible covered cases | Service delivery |
| Capacity utilization | Delivered service hours / allocated hours, with definitions recorded | Staffing and scope |
| Contribution margin | Service revenue minus defined direct delivery costs | Sustainability |
| Renewal | Renewed agreements / agreements eligible for renewal in a stated period | Continuing value |

Count sources using explicit inquiry/referral fields where possible. Do not add
tracking to the MIT library to measure service marketing. Website analytics,
if used, require appropriate privacy review and must not expose customer
application details.

## Publication gates

### Required for exploratory publication

- [ ] A real, monitored inquiry channel exists; every placeholder is replaced.
- [ ] Links resolve on the actual public website, not just in the repository.
- [ ] Copy labels the service as proposed/exploratory and prices as quote-based.
- [ ] Inquiry handling, privacy notice, consent, retention, and access are reviewed.
- [ ] Capability claims match current matrix/ledger evidence.
- [ ] Artwork rights and trademark references are reviewed.
- [ ] No fictitious customers, testimonials, certifications, or comparative claims.

### Additional gates for commercial launch

- [ ] Named delivery owner, available capacity, coverage calendar, and backup plan.
- [ ] Approved intake/escalation process and support tooling.
- [ ] Costed, approved quotes and overage/renewal/cancellation rules.
- [ ] Counsel-reviewed services contract, SOW, IP, confidentiality, liability,
  and data-handling terms.
- [ ] Response commitments are feasible and approved; no unstaffed 24/7 claims.
- [ ] Maintenance/backport offerings name versions, dates, and limitations.
- [ ] Sales copy, proposals, and website use the same approved offer boundaries.
- [ ] Billing and inquiry workflows are tested, including failure handling.
- [ ] Publication approval and its owner/date are recorded by the operator.

These are operational gates, not statements that those systems already exist.
Do not switch to approved-launch copy merely because these documents are merged.
