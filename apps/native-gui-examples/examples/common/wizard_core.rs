//! Backend-agnostic wizard workflow core (WXEX-003, B-147).
//!
//! The whole wizard is a pure-Rust state machine: pages, per-page validation,
//! conditional routing (a free plan skips billing), Back/Next/Cancel with
//! blocked forward navigation, and a review page whose commit finishes the
//! flow. `examples/gui_wizard.rs` renders it by composing ordinary widgets
//! (containers, an input page switched with `show`/`hide`, buttons), and
//! `examples/mock_wizard.rs` exercises every route and validation boundary
//! headlessly — no dedicated Wizard widget exists or is needed.

/// One step of the wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// Name and email entry.
    #[default]
    Details,
    /// Plan choice.
    Plan,
    /// Card entry; only reachable for plans that need billing.
    Billing,
    /// Summary plus the terms checkbox that unlocks Finish.
    Review,
    /// Completion page; the wizard is finished.
    Done,
}

impl Page {
    /// Every page in flow order (for the UI's page stack).
    pub const ALL: [Page; 5] = [
        Page::Details,
        Page::Plan,
        Page::Billing,
        Page::Review,
        Page::Done,
    ];

    /// Title shown above the page.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Details => "Your details",
            Self::Plan => "Choose a plan",
            Self::Billing => "Billing",
            Self::Review => "Review",
            Self::Done => "Done",
        }
    }
}

/// Subscription plans; only paid plans route through billing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Plan {
    /// No billing page, no card.
    #[default]
    Free,
    /// Paid plan; the flow asks for a card.
    Pro,
    /// Paid plan; the flow asks for a card.
    Team,
}

impl Plan {
    /// Every plan in menu order.
    pub const ALL: [Plan; 3] = [Plan::Free, Plan::Pro, Plan::Team];

    /// Menu label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Pro => "Pro - $19/month",
            Self::Team => "Team - $49/month",
        }
    }

    /// Whether choosing this plan routes through the billing page.
    pub const fn needs_billing(self) -> bool {
        !matches!(self, Self::Free)
    }
}

/// What a Back/Next/Cancel/commit call did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The wizard moved to another page.
    Moved {
        /// Page left behind.
        from: Page,
        /// Page arrived at.
        to: Page,
    },
    /// Navigation was refused; the page stayed put and the reason is in
    /// [`WizardState::note`].
    Blocked {
        /// The page that refused to move.
        page: Page,
        /// Why the move was refused.
        reason: String,
    },
    /// The review page was accepted and the wizard finished.
    Committed,
    /// The user cancelled the wizard.
    Cancelled,
    /// The wizard completed or was dismissed and is now closed.
    Closed,
}

/// The wizard's whole state: current page, answers, and the last note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardState {
    page: Page,
    name: String,
    email: String,
    plan: Plan,
    card: String,
    agreed: bool,
    committed: bool,
    cancelled: bool,
    closed: bool,
    details_edited: bool,
    billing_edited: bool,
    note: String,
}

impl Default for WizardState {
    fn default() -> Self {
        Self::new()
    }
}

impl WizardState {
    /// A fresh wizard: the details page, no answers, no notes.
    pub fn new() -> Self {
        Self {
            page: Page::Details,
            name: String::new(),
            email: String::new(),
            plan: Plan::Free,
            card: String::new(),
            agreed: false,
            committed: false,
            cancelled: false,
            closed: false,
            details_edited: false,
            billing_edited: false,
            note: String::new(),
        }
    }

    /// The page on screen.
    pub fn page(&self) -> Page {
        self.page
    }

    /// The entered name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The entered email.
    pub fn email(&self) -> &str {
        &self.email
    }

    /// The chosen plan.
    pub fn plan(&self) -> Plan {
        self.plan
    }

    /// The entered card number (raw text, spaces included).
    #[allow(dead_code)]
    pub fn card(&self) -> &str {
        &self.card
    }

    /// Whether the terms checkbox is ticked.
    pub fn agreed(&self) -> bool {
        self.agreed
    }

    /// Whether the review page was accepted.
    pub fn is_committed(&self) -> bool {
        self.committed
    }

    /// Whether the user cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// Whether the wizard was closed.
    #[allow(dead_code)]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Whether the wizard is in a terminal state that can be closed.
    #[allow(dead_code)]
    pub fn can_close(&self) -> bool {
        self.page == Page::Done || self.cancelled
    }

    /// Primary navigation action label for the current page ("Next", "Finish", or "Close").
    pub fn primary_action_label(&self) -> &'static str {
        match self.page {
            Page::Review => "Finish",
            Page::Done => "Close",
            _ if self.cancelled => "Close",
            _ => "Next",
        }
    }

    /// Whether input on the given page has been edited.
    pub fn is_edited(&self, page: Page) -> bool {
        match page {
            Page::Details => self.details_edited || !self.name.is_empty() || !self.email.is_empty(),
            Page::Plan => true,
            Page::Billing => self.billing_edited || !self.card.is_empty(),
            Page::Review => self.agreed,
            Page::Done => true,
        }
    }

    /// Active validation reason if the current page has been edited and cannot advance.
    pub fn active_validation_reason(&self) -> Option<String> {
        if !self.can_advance() && self.is_edited(self.page) {
            self.validation_for(self.page)
        } else {
            None
        }
    }

    /// The last validation or navigation message (empty when there is none).
    pub fn note(&self) -> &str {
        &self.note
    }

    /// Enters the name; clears a stale note.
    pub fn set_name(&mut self, value: impl Into<String>) {
        self.name = value.into();
        self.details_edited = true;
        self.note.clear();
    }

    /// Enters the email; clears a stale note.
    pub fn set_email(&mut self, value: impl Into<String>) {
        self.email = value.into();
        self.details_edited = true;
        self.note.clear();
    }

    /// Chooses a plan; clears a stale note.
    pub fn set_plan(&mut self, plan: Plan) {
        self.plan = plan;
        self.note.clear();
    }

    /// Enters the card number; clears a stale note.
    pub fn set_card(&mut self, value: impl Into<String>) {
        self.card = value.into();
        self.billing_edited = true;
        self.note.clear();
    }

    /// Ticks or unticks the terms checkbox; clears a stale note.
    pub fn set_agreed(&mut self, agreed: bool) {
        self.agreed = agreed;
        self.note.clear();
    }

    /// Why `page` cannot be left forward, or `None` when it is complete.
    pub fn validation_for(&self, page: Page) -> Option<String> {
        match page {
            Page::Details => {
                if self.name.trim().len() < 2 {
                    return Some("Enter your name (at least 2 characters)".to_owned());
                }
                let parts: Vec<&str> = self.email.split('@').collect();
                if parts.len() != 2 {
                    return Some("Enter a valid email address".to_owned());
                }
                let (local, domain) = (parts[0], parts[1]);
                if local.trim().is_empty()
                    || self.email.contains(' ')
                    || !domain.contains('.')
                    || domain.starts_with('.')
                    || domain.ends_with('.')
                    || domain.contains("..")
                {
                    return Some("Enter a valid email address".to_owned());
                }
                None
            }
            Page::Plan => None,
            Page::Billing => {
                if self.card_digits().len() < 12 {
                    return Some("Enter a card number (at least 12 digits)".to_owned());
                }
                None
            }
            Page::Review => {
                if !self.agreed {
                    return Some("Accept the terms to finish".to_owned());
                }
                None
            }
            Page::Done => None,
        }
    }

    /// Whether the current page may move forward.
    pub fn can_advance(&self) -> bool {
        self.page != Page::Done && self.validation_for(self.page).is_none()
    }

    /// Validates the current page and moves forward.
    ///
    /// A blocked move leaves the page, the answers, and the commit state
    /// untouched and puts the reason in [`Self::note`]. On the review page a
    /// successful call commits; on the completion page it is blocked.
    pub fn next(&mut self) -> Step {
        let from = self.page;
        if from == Page::Done {
            return self.blocked("The wizard is already complete");
        }
        if let Some(reason) = self.validation_for(from) {
            return self.blocked(&reason);
        }
        if from == Page::Review {
            return self.commit();
        }
        let to = self.forward_target();
        self.page = to;
        self.note.clear();
        Step::Moved { from, to }
    }

    /// Moves back one page, mirroring the conditional routing forward.
    ///
    /// Refused on the details page (and after completion) with the reason in
    /// [`Self::note`].
    pub fn back(&mut self) -> Step {
        let from = self.page;
        match self.backward_target() {
            Some(to) => {
                self.page = to;
                self.note.clear();
                Step::Moved { from, to }
            }
            None if from == Page::Done => self.blocked("The wizard is complete"),
            None => self.blocked("This is the first page"),
        }
    }

    /// Accepts the review page and finishes the wizard.
    ///
    /// Only the review page can commit, and only with the terms accepted.
    pub fn commit(&mut self) -> Step {
        if self.page != Page::Review {
            return self.blocked("Finish the previous pages first");
        }
        if let Some(reason) = self.validation_for(Page::Review) {
            return self.blocked(&reason);
        }
        self.committed = true;
        self.page = Page::Done;
        self.note = "Setup complete".to_owned();
        Step::Committed
    }

    /// Cancels the wizard from any page.
    pub fn cancel(&mut self) -> Step {
        self.cancelled = true;
        self.note = "Setup cancelled".to_owned();
        Step::Cancelled
    }

    /// Closes the wizard after completion or cancellation.
    pub fn close(&mut self) -> Step {
        self.closed = true;
        self.note = "Wizard closed".to_owned();
        Step::Closed
    }

    /// The review page's summary rows.
    ///
    /// The card number is masked to its last four digits, and a free plan
    /// reports "No card required" instead of leaking stale billing input.
    pub fn summary(&self) -> Vec<(String, String)> {
        let billing = if self.plan.needs_billing() {
            let digits = self.card_digits();
            if digits.is_empty() {
                "Not entered".to_owned()
            } else {
                let tail = &digits[digits.len().saturating_sub(4)..];
                format!("ending {tail}")
            }
        } else {
            "No card required".to_owned()
        };
        vec![
            ("Name".to_owned(), self.name.trim().to_owned()),
            ("Email".to_owned(), self.email.trim().to_owned()),
            ("Plan".to_owned(), self.plan.label().to_owned()),
            ("Billing".to_owned(), billing),
        ]
    }

    fn forward_target(&self) -> Page {
        match self.page {
            Page::Details => Page::Plan,
            Page::Plan => {
                if self.plan.needs_billing() {
                    Page::Billing
                } else {
                    Page::Review
                }
            }
            Page::Billing => Page::Review,
            Page::Review | Page::Done => Page::Done,
        }
    }

    fn backward_target(&self) -> Option<Page> {
        match self.page {
            Page::Details | Page::Done => None,
            Page::Plan => Some(Page::Details),
            Page::Billing => Some(Page::Plan),
            Page::Review => Some(if self.plan.needs_billing() {
                Page::Billing
            } else {
                Page::Plan
            }),
        }
    }

    fn card_digits(&self) -> String {
        self.card.chars().filter(char::is_ascii_digit).collect()
    }

    fn blocked(&mut self, reason: &str) -> Step {
        self.note = reason.to_owned();
        Step::Blocked {
            page: self.page,
            reason: reason.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_details() -> WizardState {
        let mut state = WizardState::new();
        state.set_name("Ada Lovelace");
        state.set_email("ada@example.com");
        state
    }

    #[test]
    fn new_wizard_starts_on_details_with_defaults() {
        let state = WizardState::new();
        assert_eq!(state.page(), Page::Details);
        assert_eq!(state.plan(), Plan::Free);
        assert!(!state.agreed());
        assert!(!state.is_committed());
        assert!(!state.is_cancelled());
        assert!(state.note().is_empty());
        assert!(!state.can_advance());
    }

    #[test]
    fn details_validation_checks_name_and_email() {
        let mut state = WizardState::new();
        assert_eq!(
            state.validation_for(Page::Details).as_deref(),
            Some("Enter your name (at least 2 characters)")
        );
        state.set_name("A");
        assert_eq!(
            state.validation_for(Page::Details).as_deref(),
            Some("Enter your name (at least 2 characters)")
        );
        state.set_name("Ada");
        assert_eq!(
            state.validation_for(Page::Details).as_deref(),
            Some("Enter a valid email address")
        );
        state.set_email("ada@example");
        assert_eq!(
            state.validation_for(Page::Details).as_deref(),
            Some("Enter a valid email address")
        );
        state.set_email("ada@.com");
        assert_eq!(
            state.validation_for(Page::Details).as_deref(),
            Some("Enter a valid email address")
        );
        state.set_email("ada@example.com");
        assert_eq!(state.validation_for(Page::Details), None);
        assert!(state.can_advance());
    }

    #[test]
    fn blocked_forward_navigation_keeps_the_page_and_answers() {
        let mut state = WizardState::new();
        state.set_name("Ada");
        let step = state.next();
        assert_eq!(
            step,
            Step::Blocked {
                page: Page::Details,
                reason: "Enter a valid email address".to_owned(),
            }
        );
        assert_eq!(state.page(), Page::Details);
        assert_eq!(state.name(), "Ada");
        assert_eq!(state.note(), "Enter a valid email address");
    }

    #[test]
    fn typing_clears_a_stale_note() {
        let mut state = WizardState::new();
        state.next();
        assert!(!state.note().is_empty());
        state.set_name("Ada");
        assert!(state.note().is_empty());
    }

    #[test]
    fn free_plan_skips_the_billing_page() {
        let mut state = valid_details();
        assert_eq!(
            state.next(),
            Step::Moved {
                from: Page::Details,
                to: Page::Plan
            }
        );
        assert_eq!(
            state.next(),
            Step::Moved {
                from: Page::Plan,
                to: Page::Review
            }
        );
        assert_eq!(state.page(), Page::Review);
    }

    #[test]
    fn paid_plans_route_through_billing() {
        for plan in [Plan::Pro, Plan::Team] {
            let mut state = valid_details();
            state.next();
            state.set_plan(plan);
            assert_eq!(
                state.next(),
                Step::Moved {
                    from: Page::Plan,
                    to: Page::Billing
                }
            );
            // Short card numbers are refused with the billing reason.
            state.set_card("4111 1111");
            assert_eq!(
                state.next(),
                Step::Blocked {
                    page: Page::Billing,
                    reason: "Enter a card number (at least 12 digits)".to_owned(),
                }
            );
            state.set_card("4111 1111 1111 1111");
            assert_eq!(
                state.next(),
                Step::Moved {
                    from: Page::Billing,
                    to: Page::Review
                }
            );
        }
    }

    #[test]
    fn switching_to_a_free_plan_skips_billing_again() {
        let mut state = valid_details();
        state.next();
        state.set_plan(Plan::Pro);
        state.next();
        assert_eq!(state.page(), Page::Billing);

        // Back to the plan page, pick Free, and the route skips billing.
        assert_eq!(
            state.back(),
            Step::Moved {
                from: Page::Billing,
                to: Page::Plan
            }
        );
        state.set_plan(Plan::Free);
        assert_eq!(
            state.next(),
            Step::Moved {
                from: Page::Plan,
                to: Page::Review
            }
        );
    }

    #[test]
    fn back_mirrors_the_conditional_routing() {
        let mut state = valid_details();
        state.next();
        state.set_plan(Plan::Team);
        state.next();
        state.set_card("4111 1111 1111 1111");
        state.next();
        assert_eq!(state.page(), Page::Review);

        assert_eq!(
            state.back(),
            Step::Moved {
                from: Page::Review,
                to: Page::Billing
            }
        );
        assert_eq!(
            state.back(),
            Step::Moved {
                from: Page::Billing,
                to: Page::Plan
            }
        );
        assert_eq!(
            state.back(),
            Step::Moved {
                from: Page::Plan,
                to: Page::Details
            }
        );
        assert_eq!(
            state.back(),
            Step::Blocked {
                page: Page::Details,
                reason: "This is the first page".to_owned(),
            }
        );
        assert_eq!(state.page(), Page::Details);
    }

    #[test]
    fn free_plan_review_goes_back_to_the_plan_page() {
        let mut state = valid_details();
        state.next();
        state.next();
        assert_eq!(state.page(), Page::Review);
        assert_eq!(
            state.back(),
            Step::Moved {
                from: Page::Review,
                to: Page::Plan
            }
        );
    }

    #[test]
    fn commit_needs_the_agreement_and_only_from_review() {
        let mut state = valid_details();
        assert_eq!(
            state.commit(),
            Step::Blocked {
                page: Page::Details,
                reason: "Finish the previous pages first".to_owned(),
            },
            "commit is unreachable before the review page"
        );
        assert!(!state.is_committed());

        assert_eq!(
            state.next(),
            Step::Moved {
                from: Page::Details,
                to: Page::Plan
            }
        );
        assert_eq!(
            state.next(),
            Step::Moved {
                from: Page::Plan,
                to: Page::Review
            }
        );
        assert_eq!(state.page(), Page::Review);
        assert_eq!(
            state.next(),
            Step::Blocked {
                page: Page::Review,
                reason: "Accept the terms to finish".to_owned(),
            }
        );
        assert!(!state.is_committed());

        state.set_agreed(true);
        assert_eq!(state.next(), Step::Committed);
        assert!(state.is_committed());
        assert_eq!(state.page(), Page::Done);
        assert_eq!(state.note(), "Setup complete");
    }

    #[test]
    fn done_page_refuses_further_navigation() {
        let mut state = valid_details();
        state.next();
        state.next();
        state.set_agreed(true);
        state.commit();
        assert_eq!(
            state.next(),
            Step::Blocked {
                page: Page::Done,
                reason: "The wizard is already complete".to_owned(),
            }
        );
        assert_eq!(
            state.back(),
            Step::Blocked {
                page: Page::Done,
                reason: "The wizard is complete".to_owned(),
            }
        );
        assert!(!state.can_advance());
    }

    #[test]
    fn cancel_is_available_from_any_page() {
        let mut state = valid_details();
        state.next();
        state.set_plan(Plan::Pro);
        state.next();
        assert_eq!(state.cancel(), Step::Cancelled);
        assert!(state.is_cancelled());
        assert_eq!(state.page(), Page::Billing);
        assert_eq!(state.note(), "Setup cancelled");
    }

    #[test]
    fn summary_masks_the_card_and_reports_free_billing() {
        let mut state = valid_details();
        state.set_plan(Plan::Pro);
        state.set_card("4111 1111 1111 1234");
        assert_eq!(
            state.summary(),
            vec![
                ("Name".to_owned(), "Ada Lovelace".to_owned()),
                ("Email".to_owned(), "ada@example.com".to_owned()),
                ("Plan".to_owned(), "Pro - $19/month".to_owned()),
                ("Billing".to_owned(), "ending 1234".to_owned()),
            ]
        );

        let mut free = valid_details();
        free.set_card("4111 1111 1111 1111");
        assert_eq!(
            free.summary().last().map(|(_, value)| value.as_str()),
            Some("No card required")
        );

        let empty = WizardState::new();
        assert_eq!(
            empty.summary()[0].1,
            "",
            "the summary reflects the entered values"
        );
        assert_eq!(empty.summary()[1].1, "");
    }

    #[test]
    fn invalid_email_tightened_validation() {
        let mut state = valid_details();
        for bad_email in [
            "a@@b.c",
            "a b@c.d",
            "jane@example..com",
            "ada@.com",
            "ada@example",
            "ada@example.",
            "@example.com",
            "plainaddress",
        ] {
            state.set_email(bad_email);
            assert_eq!(
                state.validation_for(Page::Details).as_deref(),
                Some("Enter a valid email address"),
                "email '{bad_email}' should be rejected"
            );
            assert!(!state.can_advance());
            assert_eq!(
                state.active_validation_reason().as_deref(),
                Some("Enter a valid email address")
            );
        }

        state.set_email("ada@example.com");
        assert_eq!(state.validation_for(Page::Details), None);
        assert!(state.can_advance());
        assert_eq!(state.active_validation_reason(), None);
    }

    #[test]
    fn action_labels_and_close_lifecycle() {
        let mut state = valid_details();
        assert_eq!(state.primary_action_label(), "Next");
        assert!(!state.can_close());
        assert!(!state.is_closed());

        state.next(); // to Plan
        assert_eq!(state.page(), Page::Plan);
        assert_eq!(state.primary_action_label(), "Next");

        state.next(); // to Review (Free plan)
        assert_eq!(state.page(), Page::Review);
        assert_eq!(state.primary_action_label(), "Finish");
        assert!(!state.can_advance());
        assert_eq!(
            state.active_validation_reason().as_deref(),
            None // not agreed yet, but checkbox has not been toggled
        );

        state.set_agreed(true);
        assert!(state.can_advance());
        assert_eq!(state.primary_action_label(), "Finish");

        state.next(); // commits to Done
        assert_eq!(state.page(), Page::Done);
        assert_eq!(state.primary_action_label(), "Close");
        assert!(state.can_close());
        assert!(!state.is_closed());

        let step = state.close();
        assert_eq!(step, Step::Closed);
        assert!(state.is_closed());
        assert_eq!(state.note(), "Wizard closed");
    }

    #[test]
    fn cancellation_enables_close() {
        let mut state = valid_details();
        state.cancel();
        assert!(state.is_cancelled());
        assert_eq!(state.primary_action_label(), "Close");
        assert!(state.can_close());
        assert_eq!(state.close(), Step::Closed);
        assert!(state.is_closed());
    }
}
