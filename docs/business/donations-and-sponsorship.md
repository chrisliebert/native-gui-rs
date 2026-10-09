# Support native-gui: Donations and Sponsorship Setup

**Recipient/operator:** Chris Liebert

**Contact:** [Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues)

**Reviewed:** 2026-10-03 UTC against the official sources below.

**Current status:** The repository already lists `chrisliebert` in
[`.github/FUNDING.yml`](../../.github/FUNDING.yml). That setting alone does not
activate payments. A public check of the expected Sponsors URL redirected to the
profile rather than confirming an active checkout. GitHub Sponsors onboarding
and a Ko-fi account/payment link are not verified as complete.

## 1. Recommended setup

Use **Ko-fi for simple one-time tips**, and **GitHub Sponsors for GitHub-native
one-time and recurring support**. Start with one working checkout; add the second
when ready. These are voluntary contributions to Chris's open-source work,
not a commercial-use license or an Assurance support plan.

| Route | Best use | Setup needed | Cost caveat |
|---|---|---|---|
| Ko-fi | Public-facing "leave a tip" link, including supporters outside GitHub | Ko-fi page plus connected PayPal and/or Stripe account | Plan-dependent platform fees plus processor/currency fees |
| GitHub Sponsors | Support from developers and organizations already using GitHub | Approved sponsored profile, identity/bank/tax onboarding and account security | Current personal-account sponsorships have no GitHub fee; organization sponsorships can incur fees |

No platform guarantees that literally everyone worldwide can pay. Eligibility,
supported regions, payment methods, account rules, and sanctions still apply.
Do not describe contributions as tax-deductible charitable donations unless a
qualified arrangement actually permits that.

## 2. Ko-fi: quickest general tipping route

Chris completes these steps directly; never put account secrets in the repo.

1. [Create a Ko-fi page](https://ko-fi.com/account/register) using your chosen
   account email. `https://github.com/chrisliebert/native-gui-rs/issues` is your public project contact; decide
   separately whether to use it for sign-in.
2. Select an available handle and page name such as **Support native-gui**. No handle
   is reserved or assumed by this document.
3. Connect PayPal, Stripe, or both in Payment Settings. Complete any required
   identity/business verification and receiving-account setup.
4. Choose your currency and one-time tip focus. Make the recurrence choice clear;
   do not default a supporter into an unexpected subscription.
5. Review the actual fee setting. Current Ko-fi documentation distinguishes Free
   and Standard; Free has no platform fee on one-time tips, while Standard applies
   a platform fee. Processor and currency fees still apply. New accounts may
   start with fee-bearing features enabled; inspect settings rather than assuming.
6. Add the profile and thank-you copy below; use native-gui-owned artwork.
7. Review what name, email, business details, and statement descriptor supporters
   see through PayPal/Stripe. Do not assume a personal account hides your identity.
8. Open the public page signed out and verify the amount, currency, recurrence,
   payment options, recipient, and confirmation flow. If an actual test payment
   is necessary, Chris explicitly authorizes it; no charge is performed here.
9. Save the verified public URL. Add that handle to the funding file and link
   the page from the README only after it is functional.

Ko-fi payments go directly to the connected processor account. Verify that
payments can actually be received, not just that a public profile renders.

## 3. GitHub Sponsors: project-native recurring support

1. Sign in to the intended account, `chrisliebert`, and open
   [GitHub Sponsors](https://github.com/sponsors).
2. Choose **Get sponsored** and confirm supported-region eligibility.
3. Decide between receiving directly and a fiscal host before onboarding; GitHub
   documents limitations on changing that selection later.
4. Complete the actual identity, bank/payment, and tax prompts and enable
   two-factor authentication. Submit sensitive details only through official
   authenticated forms, never through a repository issue or this chat.
5. Complete the profile and feature the actual native-gui repository. Use the supporter
   copy below and describe general maintenance rather than guaranteed services.
6. Enable one-time support as well as monthly support where appropriate.
   Tier publication is optional; suggested amounts below are not binding.
7. Wait for required approval. Verify that a signed-out visitor can reach the
   sponsored profile and a real sponsorship flow.
8. Confirm the existing `github: [chrisliebert]` funding entry matches the approved
   profile, publish it on the default branch, and check the repository Sponsor
   button. Add the verified Sponsors URL to README promotion.

**Fee snapshot:** GitHub currently states no fees for sponsorships from personal
accounts and up to 6% for organization-account sponsorships, with invoicing
options affecting that fee. Check the official documentation again at activation;
do not promise that every payment is universally fee-free.

## 4. GitHub funding-button wiring

The existing GitHub username is configured. Once Ko-fi is verified, add the
`ko_fi` key with the actual handle. Example only, **do not copy the placeholder
as an active destination**:

```yaml
github: [chrisliebert]
ko_fi: REPLACE_WITH_VERIFIED_KOFI_HANDLE
```

Keep only real destinations. Do not add private payment-account identifiers,
bank details, tokens, or service-sales advertising URLs. GitHub funding links
are for community financial support, not the Assurance sales funnel.

Once verified, README can offer two plain links: **Leave a one-time tip** and
**Sponsor on GitHub**. Until then, use the setup/status link and project email;
an email address is not a donation checkout.

## 5. Ready-to-use supporter copy

### Profile headline

**Help keep native-gui native, tested, and open.**

### Short bio

I am Chris Liebert, maintainer of Native GUI, a MIT-licensed Rust library for native
desktop interfaces with a headless Mock backend for application-flow tests.
Your voluntary support helps sustain the work behind the public project.

### Profile introduction

native-gui is built around native desktop controls and a shared Rust API. Keeping that
work useful takes ongoing maintenance, regression testing, documentation, and
platform-specific investigation.

If native-gui helps you, consider a one-time tip or recurring sponsorship. Contributions
support my time maintaining the public project and related development expenses.
They are not restricted grants to a particular feature unless we separately
agree otherwise.

The core remains MIT. Support is optional and does not buy priority fixes,
a support SLA, exclusive features, or additional licensing rights. Need commercial
engineering help? Ask about [Native GUI Assurance](native-gui-assurance.md) at
[Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues).

### Suggested amounts, for Chris to approve

| Option | Example amount (USD) | Description |
|---|---|---|
| One-time thank-you | $5, $15, or $50 | A voluntary contribution to ongoing open-source work |
| Monthly supporter | $5 or $15/month | Recurring general maintenance support; cancel through the platform |
| Organization supporter | $100/month | Voluntary project support, not an Assurance contract |

These are editable starting suggestions, not published tiers or approved
service prices. Allow custom amounts where the platform supports them. Avoid
reward obligations or sponsor-logo promises until a review and permission
process exists.

### Thank-you message

Thank you for supporting native-gui and my open-source maintenance work.
Your contribution is voluntary and does not change the MIT license or create
a support entitlement. For payment questions, contact
[Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues); please do not send card details.

### Donation-launch post

**Publish only after checkout verification.**

If native-gui helps you build native Rust desktop apps, you can now support its ongoing
maintenance with a one-time tip or recurring sponsorship: [verified public
payment link].

I am Chris Liebert. Contributions help sustain my work on the public project.
The core remains MIT, support is optional, and donations do not buy a support SLA.
Thank you for helping keep the project moving.

## 6. Administration and supporter trust

- Keep records of gross amounts, fees, refunds, currency conversion, and payouts.
- Ask an accountant about tax treatment, registration, reporting, and expenses
  for your jurisdiction. "Donation" does not automatically mean tax-free income.
- Do not promise charitable deductions or issue charitable receipts without a
  qualified legal basis. Provide ordinary payment confirmations where applicable.
- Disclose refunds/cancellation handling consistent with platform terms and
  applicable law; do not promise blanket "no refunds" here.
- Do not publish donor names or logos without permission; keep recognition optional.
- Publish factual maintenance updates when practical, not fabricated financial
  goals or promises to deliver a feature for every contribution.
- Separate service invoices, donation records, and commissioned engineering.
  Someone requiring a deliverable should receive a quote, not be steered to tips.

## 7. Activation checklist

- [ ] Recipient account, eligibility, identity, and payout setup completed.
- [ ] Public description, privacy exposure, fees, and currency reviewed.
- [ ] Actual checkout verified, including one-time versus recurring options.
- [ ] Public URL/handle confirmed by Chris; no placeholder destination published.
- [ ] Funding file matches activated profiles on the repository's default branch.
- [ ] README donation links added and tested signed out.
- [ ] Donation terms remain separate from Assurance service commitments.

## Official sources

- [GitHub Sponsors overview, eligibility, and fees](https://docs.github.com/en/sponsors/getting-started-with-github-sponsors/about-github-sponsors).
- [Set up a personal Sponsors account](https://docs.github.com/en/sponsors/receiving-sponsorships-through-github-sponsors/setting-up-github-sponsors-for-your-personal-account).
- [Display the repository Sponsor button](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/displaying-a-sponsor-button-in-your-repository).
- [Ko-fi getting started and payment setup](https://help.ko-fi.com/hc/en-us/articles/360014098514-Getting-started-on-Ko-fi).
- [Ko-fi fees and payment settings](https://help.ko-fi.com/hc/en-us/articles/360002506494-Does-Ko-fi-take-a-fee).
