# native-gui-rs Commercial License Agreement

**End User License Agreement (EULA)**

**Version 1.0 — Draft — September 2026**

> **⚠️ IMPORTANT: This is a DRAFT prepared for internal review. It is NOT a binding legal document. Retain qualified legal counsel to review, adapt, and finalize these terms before any commercial use.**

> **nrg Assurance is a services offering, not this software license.** Use the
> [Assurance offer and boundaries](nrg-assurance.md) and a separately reviewed
> services agreement/SOW. Prices, premium-feature lists, SLAs, and the CLA summary
> below are draft planning, not approved Assurance terms or evidence of contributor
> assent. Already-public MIT code remains governed by MIT; Assurance does not
> retroactively restrict it.

---

## Preamble: Relationship to the MIT-Licensed Core

The native-gui-rs **Core Library** — comprising the Win32, GTK4, and Mock backends, the shared `Ui`/`Backend` API, all standard widget kinds, and all example code published in the `native-gui-rs` repository — is and will remain licensed under the **MIT License** (see `LICENSE` in the repository root). Nothing in this Agreement restricts, conditions, or supersedes the rights granted by that MIT License for the Core Library.

This Agreement governs the separate **Premium Software** distributed under paid subscription tiers (Pro, Enterprise, Consortium) and any associated services. Premium Software is proprietary and is NOT covered by the MIT License.

---

## 1. Definitions

**"Licensor"** means the native-gui-rs project and its authorized commercial entity.

**"Licensee"** (or **"You"**) means the individual or legal entity that has purchased a Subscription.

**"Core Library"** means the open-source native-gui-rs crate distributed under the MIT License, including the Win32, GTK4, Cocoa, and Mock backends, all standard widget kinds (`WidgetKind` variants shipped in the MIT crate), the `Ui`/`Backend` API, declarative layout, events, menus, and all examples and documentation in the public repository.

**"Premium Software"** means proprietary software components, tools, and libraries distributed exclusively to paying Subscribers, including but not limited to:
- (a) **Premium Backend Extensions** — macOS Cocoa enhancements, mobile profiles (Android, iOS), and platform-specific optimizations beyond the Core Library;
- (b) **Advanced Controls** — PropertyGrid, StyledText (Scintilla integration), SuperGrid (virtualized DataGrid), Scientific Charting, Docking Manager, and any future controls designated as Premium;
- (c) **Visual Tooling** — WYSIWYG Builder Pro/Enterprise editions, Figma-to-Native plugin;
- (d) **Infrastructure Services** — OTA Update Cloud, Cloud Code Signing, Crash Reporting, Analytics SDKs;
- (e) **Compliance Packs** — IEC 62304 Medical Artifact Pack, Section 508/WCAG Accessibility Toolkit, Gov/Defense/ITAR Certification Materials;
- (f) **Documentation and Templates** — premium tutorials, architectural templates, starter kits, and migration tooling.

**"Subscription"** means the time-limited license purchased by Licensee under one of the tiers described in Section 3.

**"Authorized Developer"** (or **"Seat"**) means an individual human developer authorized by Licensee to access and use the Premium Software. Each Seat is personal and non-transferable between individuals.

**"Application"** means software created by Licensee that incorporates or links against the Premium Software.

**"Subscription Term"** means the period (monthly or annual) for which the Subscription is active and paid.

**"Effective Date"** means the date on which Licensee first activates the Subscription.

---

## 2. Acceptance

By downloading, installing, accessing, or using any Premium Software, You agree to be bound by the terms of this Agreement. If You are accepting on behalf of a legal entity, You represent that You have the authority to bind that entity.

If You do not agree, do not download, install, or use the Premium Software. Your use of the Core Library under the MIT License is unaffected.

---

## 3. Subscription Tiers and Scope of License

### 3.1 Pro Subscription

| Term | Detail |
|:---|:---|
| **Price** | \$49 per Authorized Developer per month, or \$499 per Authorized Developer per year |
| **Minimum Seats** | 1 |
| **Included Premium Software** | Premium Backend Extensions, basic Advanced Controls updates, standard support |
| **Distribution Rights** | Unlimited distribution of compiled Applications incorporating Premium Software |
| **Source Code Access** | Read-only access to Premium Software source for debugging; no redistribution of source |
| **Support** | Community forums + email support (48-hour business-day response target) |

### 3.2 Enterprise Subscription

| Term | Detail |
|:---|:---|
| **Price** | \$199 per Authorized Developer per month, or \$1,999 per Authorized Developer per year |
| **Minimum Seats** | 3 |
| **Included Premium Software** | All Pro inclusions, plus: full Advanced Controls suite, WYSIWYG Builder Enterprise, Infrastructure Services, Compliance Packs (as applicable to tier) |
| **Distribution Rights** | Unlimited distribution of compiled Applications; OEM redistribution rights for embedded/kiosk deployments |
| **Source Code Access** | Full source access for Premium Software; right to maintain internal forks for the duration of the Subscription Term; no redistribution of source |
| **Support** | Dedicated support channel, 24-hour business-day response target, quarterly architecture review calls |
| **SLA** | Critical bug-fix SLA: acknowledgment within 4 business hours, patch or workaround within 5 business days for Severity 1 issues |

### 3.3 Consortium Sponsor

| Term | Detail |
|:---|:---|
| **Price** | \$50,000+ per year (custom negotiation) |
| **Included** | All Enterprise inclusions for unlimited Seats within the sponsoring organization, plus: roadmap steering committee participation, dedicated engineering allocation, custom provider integrations, priority feature development |
| **Support** | Named account engineer, 4-hour critical response SLA, monthly sync calls |

### 3.4 Gov/Defense/ITAR Tier

| Term | Detail |
|:---|:---|
| **Price** | \$15,000–\$30,000 per Seat per year (custom negotiation) |
| **Included** | All Enterprise inclusions, plus: air-gapped license provisioning (no network phone-home), signed Software Bills of Materials (SBOMs), US-person-only support channel, FIPS-compliant build configurations |
| **Distribution Rights** | Node-locked or floating license deployment within classified environments |
| **Support** | US-citizen support personnel only; secure communication channels |

### 3.5 Compliance Packs (Add-On)

Compliance Packs are sold as add-ons to Enterprise or Gov/Defense subscriptions:

| Pack | Price | Includes |
|:---|:---|:---|
| IEC 62304 Medical Artifact Pack | \$25,000–\$50,000 one-time per product line | Test harness, traceability matrix, hazard analysis templates, Mock-backend verification proofs |
| Section 508 / WCAG 2.2 Accessibility Toolkit | \$10,000–\$30,000 per organization | Automated verification scripts, pre-certified VPAT templates |
| ISO 26262 Automotive Qualification (future) | Custom | Safety manual, qualification test cases, certification evidence |

---

## 4. Grant of License

### 4.1 License Grant

Subject to the terms of this Agreement and payment of applicable fees, Licensor grants Licensee a **non-exclusive, non-transferable, worldwide license** to:

(a) **Use** the Premium Software for the number of Authorized Developers specified in the Subscription;

(b) **Modify** the Premium Software source code (where source access is included) solely for internal development of Licensee's Applications;

(c) **Distribute** compiled Applications that incorporate or link against the Premium Software, in object code form only, to Licensee's end users without additional royalty or per-unit fee (except where a per-device fee is specified in a custom agreement);

(d) **Create derivative works** based on the Premium Software solely for incorporation into Licensee's Applications.

### 4.2 Restrictions

Licensee shall NOT:

(a) **Redistribute** the Premium Software source code, in whole or in part, to any third party, whether in original or modified form;

(b) **Sublicense, sell, lease, or transfer** the Premium Software or any rights under this Agreement to any third party, except as compiled object code within Licensee's Applications;

(c) **Use the Premium Software to create a competing product** — that is, a software library, framework, toolkit, or component suite whose primary purpose is to provide GUI widgets, controls, or visual layout capabilities to third-party developers;

(d) **Remove or alter** any copyright notices, license headers, or attribution embedded in the Premium Software;

(e) **Exceed the Seat count** specified in the Subscription — each Authorized Developer must be a named individual; Seats may not be shared, pooled, or used on a rotating basis;

(f) **Use the Premium Software after expiration** of the Subscription Term, except as provided in Section 7.3 (Post-Expiration Rights);

(g) **Reverse engineer, decompile, or disassemble** the Premium Software, except to the extent that applicable law expressly permits such activity notwithstanding this limitation;

(h) **Use the Premium Software for benchmarking or competitive analysis** and publish the results without prior written consent from Licensor.

---

## 5. Intellectual Property

### 5.1 Ownership

Licensor retains all right, title, and interest in the Premium Software, including all intellectual property rights. This Agreement does not transfer ownership of the Premium Software to Licensee.

### 5.2 Licensee's Applications

Licensor claims no ownership of Applications created by Licensee using the Premium Software. Licensee retains all rights to its own code, data, and content.

### 5.3 Contributions

If Licensee submits code contributions to the Core Library (the MIT-licensed repository), those contributions are governed by the repository's Contributor License Agreement (CLA), not by this Agreement. Contributions to the Core Library do not grant Licensee additional rights to the Premium Software.

### 5.4 Open-Source Components

The Premium Software may incorporate open-source components. A machine-readable notice file (`THIRD_PARTY_NOTICES.md`) will accompany each Premium Software release, listing all such components and their licenses. Licensee's use of those components is governed by their respective licenses.

---

## 6. Payment and Billing

### 6.1 Fees

Licensee shall pay the fees applicable to the selected Subscription tier. Fees are stated in US Dollars unless otherwise agreed.

### 6.2 Payment Terms

- **Monthly Subscriptions:** Billed in advance on the same calendar day each month.
- **Annual Subscriptions:** Billed in advance for the full year.
- **Consortium and Gov/Defense:** Billed per the terms of the individual agreement (typically net-30 invoice).

### 6.3 Taxes

All fees are exclusive of taxes. Licensee is responsible for all applicable sales, use, VAT, GST, or similar taxes, except for taxes based on Licensor's income.

### 6.4 Late Payment

Fees not paid within 30 days of the due date accrue interest at the lesser of 1.5% per month or the maximum rate permitted by law. Licensor may suspend access to Premium Software and support services after 15 days of non-payment following written notice.

### 6.5 Price Changes

Licensor may change Subscription prices with 60 days' written notice. Price changes take effect at the start of the next Subscription renewal period, not during an active Term.

---

## 7. Term and Termination

### 7.1 Term

This Agreement is effective from the Effective Date and continues for the duration of the Subscription Term. Subscriptions auto-renew for successive periods of the same length unless either party provides written notice of non-renewal at least 30 days before the end of the current Term.

### 7.2 Termination for Cause

Either party may terminate this Agreement immediately upon written notice if the other party:
- (a) Materially breaches this Agreement and fails to cure the breach within 30 days of written notice; or
- (b) Becomes insolvent, files for bankruptcy, or ceases to operate in the ordinary course of business.

### 7.3 Post-Expiration Rights

Upon expiration or termination of the Subscription:

(a) **Licensee must cease all use** of the Premium Software for new development within 30 days.

(b) **Applications already distributed** to end users prior to expiration may continue to operate indefinitely. Licensee is not required to recall, disable, or patch already-shipped Applications.

(c) **No new builds:** Licensee may not compile new versions of Applications incorporating Premium Software after the Subscription expires.

(d) **Support and updates cease** immediately upon expiration.

(e) **Source code copies** (where source access was included) must be deleted or destroyed within 30 days, except that Licensee may retain one archival copy solely for the purpose of maintaining already-shipped Applications (bug fixes only, no new features).

### 7.4 Survival

Sections 4.2 (Restrictions), 5 (Intellectual Property), 8 (Warranty Disclaimer), 9 (Limitation of Liability), 10 (Indemnification), and 12 (General) survive termination.

---

## 8. Warranty Disclaimer

THE PREMIUM SOFTWARE IS PROVIDED **"AS IS"** AND **"AS AVAILABLE."** TO THE MAXIMUM EXTENT PERMITTED BY APPLICABLE LAW, LICENSOR DISCLAIMS ALL WARRANTIES, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, TITLE, AND NON-INFRINGEMENT.

LICENSOR DOES NOT WARRANT THAT THE PREMIUM SOFTWARE WILL BE UNINTERRUPTED, ERROR-FREE, OR FREE OF HARMFUL COMPONENTS.

**Enterprise and Consortium SLA commitments** (Section 3.2, 3.3) constitute service-level targets, not warranties. Failure to meet an SLA target entitles Licensee to the remedies described in the SLA addendum, not to damages under this Section.

---

## 9. Limitation of Liability

### 9.1 Exclusion of Consequential Damages

TO THE MAXIMUM EXTENT PERMITTED BY LAW, IN NO EVENT SHALL LICENSOR BE LIABLE FOR ANY INDIRECT, INCIDENTAL, SPECIAL, CONSEQUENTIAL, OR PUNITIVE DAMAGES, OR ANY LOSS OF PROFITS, REVENUE, DATA, OR BUSINESS OPPORTUNITY, ARISING OUT OF OR RELATED TO THIS AGREEMENT, REGARDLESS OF THE THEORY OF LIABILITY.

### 9.2 Cap on Liability

LICENSOR'S TOTAL AGGREGATE LIABILITY UNDER THIS AGREEMENT SHALL NOT EXCEED THE GREATER OF:
- (a) THE FEES ACTUALLY PAID BY LICENSEE TO LICENSOR IN THE **TWELVE (12) MONTHS** IMMEDIATELY PRECEDING THE EVENT GIVING RISE TO THE CLAIM; OR
- (b) **FIVE HUNDRED US DOLLARS (\$500)**.

### 9.3 Exceptions

The limitations in Sections 9.1 and 9.2 do not apply to:
- (a) Licensee's breach of Section 4.2 (Restrictions);
- (b) Either party's indemnification obligations under Section 10;
- (c) Liability that cannot be limited under applicable law.

---

## 10. Indemnification

### 10.1 By Licensor

Licensor shall defend, indemnify, and hold harmless Licensee from third-party claims alleging that Licensee's authorized use of the Premium Software infringes a third party's patent, copyright, or trade secret, provided that:
- (a) Licensee promptly notifies Licensor of the claim;
- (b) Licensor has sole control of the defense and settlement; and
- (c) Licensee provides reasonable cooperation.

If the Premium Software is found to infringe, Licensor may, at its option: (i) obtain the right for Licensee to continue using the Software; (ii) modify the Software to be non-infringing; or (iii) terminate the Subscription and refund prepaid fees for the remaining Term.

### 10.2 By Licensee

Licensee shall defend, indemnify, and hold harmless Licensor from third-party claims arising from: (a) Licensee's Applications; (b) Licensee's use of the Premium Software in violation of this Agreement; or (c) Licensee's end users' use of Licensee's Applications.

---

## 11. Data and Privacy

### 11.1 Telemetry

The Core Library and the Premium Software libraries contain **zero telemetry, tracking, or phone-home functionality.** The libraries do not collect, transmit, or store any data about Licensee, end users, or Applications.

### 11.2 Infrastructure Services

Infrastructure Services (OTA Update Cloud, Crash Reporting, Analytics) process data as described in the Infrastructure Services Data Processing Addendum (DPA), available at [URL]. Licensee is the data controller; Licensor processes data solely on Licensee's behalf and instructions.

### 11.3 License Verification

Subscription access is verified via license key or account authentication at download/build time. No runtime license checks are embedded in compiled Applications. Air-gapped tiers use offline license keys with no network verification.

---

## 12. General

### 12.1 Governing Law

This Agreement is governed by the laws of [STATE/JURISDICTION], without regard to conflicts-of-law principles.

### 12.2 Dispute Resolution

Any dispute arising under this Agreement shall be resolved by binding arbitration administered by [ARBITRATION BODY] under its Commercial Arbitration Rules, with the seat of arbitration in [CITY, STATE]. Judgment on the award may be entered in any court of competent jurisdiction. Either party may seek injunctive relief in any court to protect its intellectual property rights.

### 12.3 Assignment

Licensee may not assign this Agreement without Licensor's prior written consent, except in connection with a merger, acquisition, or sale of substantially all of Licensee's assets. Licensor may assign this Agreement freely.

### 12.4 Entire Agreement

This Agreement, together with any Order Form, SLA Addendum, and DPA, constitutes the entire agreement between the parties regarding the Premium Software and supersedes all prior agreements and understandings.

### 12.5 Severability

If any provision is held unenforceable, the remaining provisions remain in full force and effect.

### 12.6 Waiver

Failure to enforce any right under this Agreement does not constitute a waiver of that right.

### 12.7 Notices

Notices under this Agreement must be in writing and delivered to the email addresses associated with the Subscription account (for Licensee) and to legal@[domain] (for Licensor).

### 12.8 Export Compliance

Licensee shall comply with all applicable export control laws and regulations, including US Export Administration Regulations (EAR) and, where applicable, ITAR. Licensee shall not export or re-export the Premium Software to any prohibited destination, entity, or person.

### 12.9 US Government End Users

If Licensee is a US Government agency, the Premium Software is provided as "commercial computer software" and "commercial computer software documentation" as defined in DFARS 252.227-7014 and FAR 12.212. Use, duplication, and disclosure are subject to the terms of this Agreement.

---

## 13. Contacting Licensor

For questions about this Agreement, licensing, or commercial terms:

- **Email:** legal@[domain]
- **Web:** [URL]/licensing

---

*End of Agreement*

---

## Appendix A: Contributor License Agreement (CLA) — Summary

> The full CLA is a separate document. This summary is provided for convenience.

By submitting a contribution (pull request, patch, or other code submission) to the native-gui-rs Core Library repository, You agree that:

1. **You grant** the project a perpetual, worldwide, non-exclusive, royalty-free, irrevocable license to use, reproduce, modify, distribute, and sublicense Your contribution under the MIT License and/or any future license adopted by the project.

2. **You represent** that You have the legal right to grant this license and that Your contribution is Your original work (or You have the right to submit it).

3. **You understand** that Your contribution becomes part of the MIT-licensed Core Library and may be incorporated into the Premium Software. This does not entitle You to a free Premium Software license.

4. **You are not required** to provide support for Your contribution.

---

## Appendix B: Licensing FAQ

### Q: Does the Core Library remain MIT forever?

**A: Yes.** The Core Library (Win32, GTK4, Cocoa, and Mock backends, standard widgets, `Ui`/`Backend` API, examples) is and will remain MIT-licensed. We will never retroactively relicense existing MIT code. The MIT license is irrevocable.

### Q: What happens if I stop paying?

**A:** Applications you've already shipped continue to work — they're compiled binaries, and we don't embed runtime license checks. You just can't compile new versions using Premium components after your Subscription expires. See Section 7.3.

### Q: Can I use the MIT Core Library commercially without paying?

**A: Absolutely.** The MIT License permits unrestricted commercial use, modification, and distribution. You only need a paid Subscription to access the Premium Software (Advanced Controls, Premium Backend Extensions, Compliance Packs, etc.).

### Q: Do you embed any license-check DRM in compiled apps?

**A: No.** Zero runtime license verification. Zero telemetry. Your compiled Applications do not phone home. Period.

### Q: How does Seat counting work?

**A:** Each Seat is a named individual developer. If Alice and Bob both use Premium Software, that's 2 Seats. If Alice leaves and Carol joins, you reassign Alice's Seat to Carol (notify us). Seats cannot be shared simultaneously.

### Q: Can I use Premium Software in an air-gapped / classified environment?

**A:** Yes. The Gov/Defense/ITAR tier provides offline license keys with no network verification. No telemetry, no phone-home, no cloud dependency. See Section 3.4.

### Q: Is there a free tier for small businesses or startups?

**A:** The MIT Core Library is free for everyone, including commercial use. We are evaluating a startup/small-business discount for the Pro tier (similar to Qt's Small Business program). Contact us for current offers.
