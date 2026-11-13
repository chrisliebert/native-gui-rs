//! Headless walkthrough of the wizard core (WXEX-003, B-147).
//!
//! Exercises every route and validation boundary the native `gui_wizard`
//! exposes interactively: blocked forward navigation, conditional routing
//! (free plans skip billing), Back mirroring the route, the review gate, the
//! commit, cancellation, and the masked summary.

#[path = "common/wizard_core.rs"]
mod wizard_core;

use wizard_core::{Page, Plan, Step, WizardState};

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }

    fn moved(&mut self, step: &Step, from: Page, to: Page, label: &str) {
        self.check(
            step == &Step::Moved { from, to },
            &format!("{label} ({from:?} -> {to:?})"),
        );
    }

    fn blocked(&mut self, step: &Step, page: Page, reason: &str, label: &str) {
        self.check(
            step == &Step::Blocked {
                page,
                reason: reason.to_owned(),
            },
            &format!("{label} ({reason})"),
        );
    }
}

fn valid_details() -> WizardState {
    let mut state = WizardState::new();
    state.set_name("Ada Lovelace");
    state.set_email("ada@example.com");
    state
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    // 1. A fresh wizard starts on the details page with nothing filled in.
    {
        let state = WizardState::new();
        harness.check(state.page() == Page::Details, "starts on the details page");
        harness.check(state.plan() == Plan::Free, "defaults to the free plan");
        harness.check(!state.can_advance(), "cannot advance without details");
        harness.check(state.note().is_empty(), "starts without a note");
        harness.check(
            state.primary_action_label() == "Next",
            "starts with Next action label",
        );
        harness.check(!state.can_close(), "fresh wizard cannot be closed");
        harness.check(!state.is_closed(), "fresh wizard is not closed");
        harness.check(
            Page::Details.title() == "Your details" && Page::Done.title() == "Done",
            "every page exposes its title",
        );
        harness.check(
            Page::ALL.len() == 5 && Plan::ALL.len() == 3,
            "the page and plan lists are complete",
        );
    }

    // 2. Blocked forward navigation names the missing field and stays put.
    {
        let mut state = WizardState::new();
        let step = state.next();
        harness.blocked(
            &step,
            Page::Details,
            "Enter your name (at least 2 characters)",
            "empty name is refused",
        );
        harness.check(
            state.page() == Page::Details,
            "blocked next stays on details",
        );

        state.set_name("Ada");
        let step = state.next();
        harness.blocked(
            &step,
            Page::Details,
            "Enter a valid email address",
            "missing email is refused",
        );
        harness.check(
            state.name() == "Ada",
            "blocked navigation keeps the entered answers",
        );

        // Tightened email validation and inline reason
        for bad_email in [
            "a@@b.c",
            "a b@c.d",
            "jane@example..com",
            "ada@.com",
            "ada@example",
            "ada@example.",
        ] {
            state.set_email(bad_email);
            harness.check(
                state.validation_for(Page::Details).as_deref()
                    == Some("Enter a valid email address"),
                &format!("invalid email '{bad_email}' reports validation reason"),
            );
            harness.check(
                state.active_validation_reason().as_deref()
                    == Some("Enter a valid email address"),
                &format!("active validation reason for '{bad_email}' is shown"),
            );
            harness.check(
                !state.can_advance(),
                &format!("Next disabled for '{bad_email}'"),
            );
        }

        state.set_email("ada@example.com");
        harness.check(
            state.email() == "ada@example.com",
            "the entered email is stored",
        );
        harness.check(
            state.note().is_empty(),
            "typing clears the stale validation note",
        );
        harness.check(state.can_advance(), "valid details unlock Next");
        harness.check(
            state.active_validation_reason().is_none(),
            "valid details clear active validation reason",
        );
    }

    // 3. The free route: details -> plan -> review, skipping billing.
    {
        let mut state = valid_details();
        let step = state.next();
        harness.moved(
            &step,
            Page::Details,
            Page::Plan,
            "details lead to the plan page",
        );
        let step = state.next();
        harness.moved(&step, Page::Plan, Page::Review, "free plan skips billing");
        harness.check(
            state.validation_for(Page::Review).is_some(),
            "the review page is not complete before the terms",
        );
    }

    // 4. Paid routes stop at billing, and a short card is refused.
    for plan in [Plan::Pro, Plan::Team] {
        let mut state = valid_details();
        state.next();
        state.set_plan(plan);
        let step = state.next();
        harness.moved(
            &step,
            Page::Plan,
            Page::Billing,
            &format!("{plan:?} routes through billing"),
        );
        let step = state.next();
        harness.blocked(
            &step,
            Page::Billing,
            "Enter a card number (at least 12 digits)",
            &format!("{plan:?} refuses a short card number"),
        );
        state.set_card("4111 1111 1111 1111");
        harness.check(
            state.card() == "4111 1111 1111 1111",
            "the raw card text (spaces included) is stored",
        );
        let step = state.next();
        harness.moved(
            &step,
            Page::Billing,
            Page::Review,
            "a valid card reaches review",
        );
    }

    // 5. Switching back to a free plan skips billing again.
    {
        let mut state = valid_details();
        state.next();
        state.set_plan(Plan::Team);
        state.next();
        harness.check(state.page() == Page::Billing, "team reaches billing");
        let step = state.back();
        harness.moved(
            &step,
            Page::Billing,
            Page::Plan,
            "back returns to the plan page",
        );
        state.set_plan(Plan::Free);
        let step = state.next();
        harness.moved(
            &step,
            Page::Plan,
            Page::Review,
            "free plan skips billing after switching",
        );
    }

    // 6. Back mirrors the conditional route all the way to the first page.
    {
        let mut state = valid_details();
        state.next();
        state.set_plan(Plan::Pro);
        state.next();
        state.set_card("4111 1111 1111 1111");
        state.next();
        harness.check(state.page() == Page::Review, "paid route reaches review");
        let step = state.back();
        harness.moved(
            &step,
            Page::Review,
            Page::Billing,
            "review backs to billing",
        );
        let step = state.back();
        harness.moved(&step, Page::Billing, Page::Plan, "billing backs to plan");
        let step = state.back();
        harness.moved(&step, Page::Plan, Page::Details, "plan backs to details");
        let step = state.back();
        harness.blocked(
            &step,
            Page::Details,
            "This is the first page",
            "details refuses back",
        );
    }

    // 7. The review gate: commit needs the agreement, and only from review.
    {
        let mut state = valid_details();
        let step = state.commit();
        harness.blocked(
            &step,
            Page::Details,
            "Finish the previous pages first",
            "commit is refused before the review page",
        );
        state.next();
        state.next();
        harness.check(state.page() == Page::Review, "free route reaches review");
        let step = state.next();
        harness.blocked(
            &step,
            Page::Review,
            "Accept the terms to finish",
            "review refuses to finish without the terms",
        );
        harness.check(!state.is_committed(), "a refused finish does not commit");
        state.set_agreed(true);
        harness.check(state.agreed(), "the agreement is recorded");
        harness.check(
            state.primary_action_label() == "Finish",
            "review page labels action Finish",
        );
        let step = state.next();
        harness.check(step == Step::Committed, "accepting the terms commits");
        harness.check(state.is_committed(), "commit state is recorded");
        harness.check(
            state.page() == Page::Done,
            "the wizard lands on the done page",
        );
        harness.check(
            state.note() == "Setup complete",
            "the done page carries the summary note",
        );
    }

    // 8. The done page refuses further navigation and provides an enabled Close action.
    {
        let mut state = valid_details();
        state.next();
        state.next();
        state.set_agreed(true);
        state.commit();
        let step = state.next();
        harness.blocked(
            &step,
            Page::Done,
            "The wizard is already complete",
            "done refuses Next",
        );
        let step = state.back();
        harness.blocked(
            &step,
            Page::Done,
            "The wizard is complete",
            "done refuses Back",
        );
        harness.check(!state.can_advance(), "the done page is terminal");
        harness.check(
            state.primary_action_label() == "Close",
            "done page labels action Close",
        );
        harness.check(state.can_close(), "done page allows closing");
        harness.check(!state.is_closed(), "done page is not closed initially");
        let close_step = state.close();
        harness.check(close_step == Step::Closed, "close() returns Step::Closed");
        harness.check(state.is_closed(), "wizard is marked closed");
        harness.check(state.note() == "Wizard closed", "close note is recorded");
    }

    // 9. Cancel is available from any page and records the outcome.
    {
        let mut state = valid_details();
        state.next();
        state.set_plan(Plan::Pro);
        state.next();
        harness.check(state.page() == Page::Billing, "cancel starts from billing");
        let step = state.cancel();
        harness.check(step == Step::Cancelled, "cancel reports the outcome");
        harness.check(state.is_cancelled(), "cancel state is recorded");
        harness.check(state.note() == "Setup cancelled", "cancel leaves a message");
        harness.check(
            state.page() == Page::Billing,
            "cancel does not move the page",
        );
        harness.check(
            state.primary_action_label() == "Close",
            "cancelled wizard labels action Close",
        );
        harness.check(state.can_close(), "cancelled wizard allows closing");
        let close_step = state.close();
        harness.check(
            close_step == Step::Closed,
            "closing cancelled wizard returns Step::Closed",
        );
        harness.check(state.is_closed(), "cancelled wizard is marked closed");
    }

    // 10. The summary masks the card and reports free billing honestly.
    {
        let mut state = valid_details();
        state.set_plan(Plan::Pro);
        state.set_card("4111 1111 1111 1234");
        let rows = state.summary();
        harness.check(rows.len() == 4, "the review page shows four rows");
        harness.check(
            rows[0].1 == "Ada Lovelace",
            "the summary shows the trimmed name",
        );
        harness.check(
            rows[1].1 == "ada@example.com",
            "the summary shows the email",
        );
        harness.check(
            rows[2].1 == "Pro - $19/month",
            "the summary shows the plan label",
        );
        harness.check(
            rows[3].1 == "ending 1234",
            "the summary masks the card to its last four digits",
        );
        harness.check(
            !rows[3].1.contains("4111 1111 1111 1234"),
            "the full card number never appears in the summary",
        );

        let mut free = valid_details();
        free.set_card("4111 1111 1111 1111");
        harness.check(
            free.summary()[3].1 == "No card required",
            "a free plan reports that no card is required",
        );
    }

    if harness.failures == 0 {
        println!(
            "mock_wizard PASS — {} scenarios, {} pages, {} plans",
            harness.scenarios,
            Page::ALL.len(),
            Plan::ALL.len()
        );
    } else {
        println!(
            "mock_wizard FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
