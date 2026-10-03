//! In-process end-to-end test driver.
//!
//! This first implementation is gated by the `e2e` feature and currently
//! supports Mock-only actions. Native input, capture, dialogs, and additional
//! backend implementations remain separate, evidence-gated work.

use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use crate::access::AccessibleRole;
use crate::backend::mock::MockBackend;
use crate::error::{GuiError, GuiResult};
use crate::events::UiEvent;
use crate::ui::{Backend, LoopFlow, Ui};
use crate::widgets::{WidgetId, WidgetKind, WidgetProperty, WidgetSpec};

/// Backend operations available to this E2E implementation.
///
/// This trait is sealed and implemented only for Mock in this delivery. The
/// native lanes must add explicit action evidence before they implement it.
#[doc(hidden)]
pub trait E2eBackend: Backend + e2e_backend_sealed::Sealed {
    fn e2e_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<(String, usize)>;
    fn e2e_check(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()>;
}

mod e2e_backend_sealed {
    pub trait Sealed {}
}

impl e2e_backend_sealed::Sealed for MockBackend {}

impl E2eBackend for MockBackend {
    fn e2e_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<(String, usize)> {
        let (new_text, caret) = {
            let spec = self
                .created
                .get_mut(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            spec.ensure_property(WidgetProperty::TextSelection)?;

            let current = spec.text.as_deref().unwrap_or_default();
            let chars: Vec<char> = current.chars().collect();
            let (start, end) = spec.text_selection.unwrap_or((chars.len(), chars.len()));
            if start > end || end > chars.len() {
                return Err(GuiError::Backend(
                    "E2E text selection is outside the current text".to_owned(),
                ));
            }

            let inserted: Vec<char> = text.chars().collect();
            let mut updated = Vec::with_capacity(chars.len() - (end - start) + inserted.len());
            updated.extend_from_slice(&chars[..start]);
            updated.extend(inserted.iter().copied());
            updated.extend_from_slice(&chars[end..]);
            let caret = start + inserted.len();
            let new_text: String = updated.into_iter().collect();
            spec.text = Some(new_text.clone());
            spec.text_selection = Some((caret, caret));
            (new_text, caret)
        };
        self.events.push_back(UiEvent::TextChanged {
            widget_id,
            text: new_text.clone(),
        });
        Ok((new_text, caret))
    }

    fn e2e_check(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let changed = {
            let spec = self
                .created
                .get_mut(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            spec.ensure_property(WidgetProperty::Checked)?;
            let changed = spec.checked != Some(checked);
            spec.checked = Some(checked);
            changed
        };
        if changed {
            self.events
                .push_back(UiEvent::Toggled { widget_id, checked });
        }
        Ok(())
    }
}

/// Options for a bounded E2E wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitOptions {
    /// Maximum time to wait.
    pub timeout: Duration,
    /// Delay between predicate checks; waits cap each sleep at 25 ms.
    pub poll_interval: Duration,
}

impl WaitOptions {
    /// Creates wait options with a 10 ms polling interval.
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            poll_interval: Duration::from_millis(10),
        }
    }

    /// Replaces the polling interval.
    pub fn poll_interval(mut self, interval: Duration) -> Self {
        self.poll_interval = interval;
        self
    }
}

impl Default for WaitOptions {
    fn default() -> Self {
        Self::new(Duration::from_secs(1))
    }
}

/// A query over the owning UI's shared widget graph.
#[derive(Debug, Clone, Default)]
pub struct Locator {
    selectors: Vec<Selector>,
    relations: Vec<Relation>,
}

impl Locator {
    /// Matches one exact widget identifier.
    pub fn id(widget_id: WidgetId) -> Self {
        Self::with_selector(Selector::Id(widget_id))
    }

    /// Matches an explicit driver-bound automation name.
    pub fn name(name: impl Into<String>) -> Self {
        Self::with_selector(Selector::Name(name.into()))
    }

    /// Matches an explicit driver-bound test identifier.
    pub fn test_id(test_id: impl Into<String>) -> Self {
        Self::with_selector(Selector::TestId(test_id.into()))
    }

    /// Matches the shared accessibility role and effective accessible label.
    pub fn role(role: AccessibleRole, label: impl Into<String>) -> Self {
        Self::with_selector(Selector::Role(role, label.into()))
    }

    /// Matches a shared widget kind.
    pub fn kind(kind: WidgetKind) -> Self {
        Self::with_selector(Selector::Kind(kind))
    }

    /// Matches the exact shared text projection.
    pub fn text(text: impl Into<String>) -> Self {
        Self::with_selector(Selector::Text(text.into()))
    }

    /// Restricts matches to widgets whose immediate parent matches `parent`.
    pub fn child_of(mut self, parent: Locator) -> Self {
        self.relations.push(Relation::ChildOf(Box::new(parent)));
        self
    }

    /// Restricts matches to descendants of `ancestor`.
    pub fn descendant_of(mut self, ancestor: Locator) -> Self {
        self.relations
            .push(Relation::DescendantOf(Box::new(ancestor)));
        self
    }

    /// Restricts matches to a window and its descendants.
    pub fn in_window(mut self, window: Locator) -> Self {
        self.relations.push(Relation::InWindow(Box::new(window)));
        self
    }

    fn with_selector(selector: Selector) -> Self {
        Self {
            selectors: vec![selector],
            relations: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
enum Selector {
    Id(WidgetId),
    Name(String),
    TestId(String),
    Role(AccessibleRole, String),
    Kind(WidgetKind),
    Text(String),
}

#[derive(Debug, Clone)]
enum Relation {
    ChildOf(Box<Locator>),
    DescendantOf(Box<Locator>),
    InWindow(Box<Locator>),
}

/// An owned driver for one UI and its application event handler.
///
/// Elements are session-bound, non-thread-safe handles. This first driver
/// supports Mock actions only; native backend actions are added by later
/// capability gates.
pub struct Driver<B: E2eBackend, H> {
    ui: Ui<B>,
    handler: H,
    names: HashMap<String, WidgetId>,
    test_ids: HashMap<String, WidgetId>,
    session: Rc<()>,
}

impl<B: E2eBackend, H> Driver<B, H> {
    /// Creates a driver that owns `ui` and the application's event handler.
    pub fn new(ui: Ui<B>, handler: H) -> Self {
        Self {
            ui,
            handler,
            names: HashMap::new(),
            test_ids: HashMap::new(),
            session: Rc::new(()),
        }
    }

    /// Returns the owned UI for read-only inspection between driver steps.
    pub fn ui(&self) -> &Ui<B> {
        &self.ui
    }

    /// Returns the owned UI for application setup between driver steps.
    ///
    /// Removing a widget through this reference invalidates its existing
    /// elements. Locator bindings to removed widgets do not match.
    pub fn ui_mut(&mut self) -> &mut Ui<B> {
        &mut self.ui
    }

    /// Binds an explicit automation name to a live widget.
    pub fn bind_name(&mut self, widget_id: WidgetId, name: impl Into<String>) -> GuiResult<()> {
        self.bind(widget_id, name.into(), false)
    }

    /// Binds an explicit test identifier to a live widget.
    pub fn bind_test_id(
        &mut self,
        widget_id: WidgetId,
        test_id: impl Into<String>,
    ) -> GuiResult<()> {
        self.bind(widget_id, test_id.into(), true)
    }

    /// Returns every matching element in ascending `WidgetId` order.
    pub fn find_all(&self, locator: &Locator) -> GuiResult<Vec<Element>> {
        let mut matches = Vec::new();
        for spec in self.ui.e2e_widget_specs() {
            if self.matches_locator(spec.id, locator)? {
                matches.push(spec.id);
            }
        }
        matches.sort_by_key(|id| id.0);
        Ok(matches
            .into_iter()
            .map(|widget_id| self.element(widget_id))
            .collect())
    }

    /// Returns no element for zero matches and errors when the locator is ambiguous.
    pub fn find(&self, locator: &Locator) -> GuiResult<Option<Element>> {
        let mut matches = self.find_all(locator)?;
        match matches.len() {
            0 => Ok(None),
            1 => Ok(matches.pop()),
            count => Err(GuiError::Backend(format!(
                "E2E locator matched {count} widgets; expected at most one"
            ))),
        }
    }

    /// Requires exactly one match.
    pub fn expect_one(&self, locator: &Locator) -> GuiResult<Element> {
        self.find(locator)?.ok_or_else(|| {
            GuiError::Backend("E2E locator matched no widgets; expected exactly one".to_owned())
        })
    }

    /// Waits for exactly one match, failing immediately if the locator is ambiguous.
    pub fn wait_for(&mut self, locator: &Locator, options: WaitOptions) -> GuiResult<Element>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        let deadline = self.deadline(options)?;
        loop {
            if let Some(element) = self.find(locator)? {
                return Ok(element);
            }
            if Instant::now() >= deadline {
                return Err(GuiError::Backend("E2E wait timed out".to_owned()));
            }
            self.pump()?;
            self.pause_until(deadline, options)?;
        }
    }

    /// Rechecks a predicate until it succeeds or its finite deadline expires.
    pub fn wait_until<F>(&mut self, options: WaitOptions, mut predicate: F) -> GuiResult<()>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
        F: FnMut(&mut Self) -> GuiResult<bool>,
    {
        let deadline = self.deadline(options)?;
        loop {
            if predicate(self)? {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(GuiError::Backend("E2E wait timed out".to_owned()));
            }
            self.pump()?;
            self.pause_until(deadline, options)?;
        }
    }

    fn bind(&mut self, widget_id: WidgetId, value: String, test_id: bool) -> GuiResult<()> {
        if value.is_empty() {
            return Err(GuiError::Backend(
                "E2E names and test ids must not be empty".to_owned(),
            ));
        }
        if self.ui.widget(widget_id).is_none() {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let registry = if test_id {
            &mut self.test_ids
        } else {
            &mut self.names
        };
        registry.retain(|_, existing_id| self.ui.widget(*existing_id).is_some());
        if registry
            .get(&value)
            .is_some_and(|existing_id| *existing_id != widget_id)
        {
            return Err(GuiError::Backend(format!(
                "E2E binding {value:?} is already registered"
            )));
        }
        registry.insert(value, widget_id);
        Ok(())
    }

    fn element(&self, widget_id: WidgetId) -> Element {
        Element {
            widget_id,
            session: Rc::downgrade(&self.session),
            _thread_affine: PhantomData,
        }
    }

    fn validate_element(&self, element: &Element) -> GuiResult<&WidgetSpec> {
        if !Weak::ptr_eq(&element.session, &Rc::downgrade(&self.session)) {
            return Err(GuiError::Backend(
                "E2E element belongs to a different or expired driver session".to_owned(),
            ));
        }
        self.ui
            .widget(element.widget_id)
            .ok_or(GuiError::WidgetNotFound(element.widget_id.0))
    }

    fn matches_locator(&self, widget_id: WidgetId, locator: &Locator) -> GuiResult<bool> {
        let Some(spec) = self.ui.widget(widget_id) else {
            return Ok(false);
        };
        for selector in &locator.selectors {
            let matches = match selector {
                Selector::Id(id) => *id == widget_id,
                Selector::Name(name) => self.names.get(name) == Some(&widget_id),
                Selector::TestId(test_id) => self.test_ids.get(test_id) == Some(&widget_id),
                Selector::Role(role, label) => {
                    spec.accessibility.role == *role
                        && spec
                            .accessibility
                            .name
                            .as_deref()
                            .or(spec.text.as_deref())
                            .unwrap_or_default()
                            == label
                }
                Selector::Kind(kind) => spec.kind == *kind,
                Selector::Text(text) => spec.text.as_deref().unwrap_or_default() == text,
            };
            if !matches {
                return Ok(false);
            }
        }

        for relation in &locator.relations {
            match relation {
                Relation::ChildOf(parent_locator) => {
                    let Some(parent_id) = spec.parent else {
                        return Ok(false);
                    };
                    self.require_live_parent(parent_id)?;
                    if !self.matches_locator(parent_id, parent_locator)? {
                        return Ok(false);
                    }
                }
                Relation::DescendantOf(ancestor_locator) => {
                    if !self.has_matching_ancestor(widget_id, ancestor_locator, false)? {
                        return Ok(false);
                    }
                }
                Relation::InWindow(window_locator) => {
                    if !self.has_matching_ancestor(widget_id, window_locator, true)? {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }

    fn has_matching_ancestor(
        &self,
        widget_id: WidgetId,
        locator: &Locator,
        include_self: bool,
    ) -> GuiResult<bool> {
        let mut cursor = if include_self {
            Some(widget_id)
        } else {
            self.ui.widget(widget_id).and_then(|spec| spec.parent)
        };
        let mut visited = HashSet::new();
        while let Some(ancestor_id) = cursor {
            if !visited.insert(ancestor_id) {
                return Err(GuiError::Backend(
                    "E2E widget graph contains a parent cycle".to_owned(),
                ));
            }
            let ancestor = self.require_live_parent(ancestor_id)?;
            if include_self && ancestor.kind == WidgetKind::Window {
                if self.matches_locator(ancestor_id, locator)? {
                    return Ok(true);
                }
            } else if !include_self && self.matches_locator(ancestor_id, locator)? {
                return Ok(true);
            }
            cursor = ancestor.parent;
        }
        Ok(false)
    }

    fn require_live_parent(&self, widget_id: WidgetId) -> GuiResult<&WidgetSpec> {
        self.ui.widget(widget_id).ok_or_else(|| {
            GuiError::Backend(format!(
                "E2E widget graph references missing parent {}",
                widget_id.0
            ))
        })
    }

    fn deadline(&self, options: WaitOptions) -> GuiResult<Instant> {
        if options.poll_interval.is_zero() {
            return Err(GuiError::Backend(
                "E2E poll interval must be greater than zero".to_owned(),
            ));
        }
        Instant::now()
            .checked_add(options.timeout)
            .ok_or_else(|| GuiError::Backend("E2E wait deadline overflow".to_owned()))
    }

    fn pause_until(&self, deadline: Instant, options: WaitOptions) -> GuiResult<()> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let slice = options
            .poll_interval
            .min(Duration::from_millis(25))
            .min(remaining);
        if !slice.is_zero() {
            std::thread::sleep(slice);
        }
        Ok(())
    }

    fn pump(&mut self) -> GuiResult<usize>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        let ui = &mut self.ui;
        let handler = &mut self.handler;
        ui.dispatch_events_with(|ui, event| handler(ui, event))
    }
}

impl<B: E2eBackend, H> Driver<B, H>
where
    H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
{
    fn ensure_actionable(&self, widget_id: WidgetId) -> GuiResult<&WidgetSpec> {
        let mut cursor = Some(widget_id);
        let mut visited = HashSet::new();
        let mut target = None;
        while let Some(id) = cursor {
            if !visited.insert(id) {
                return Err(GuiError::Backend(
                    "E2E widget graph contains a parent cycle".to_owned(),
                ));
            }
            let spec = self.ui.widget(id).ok_or(GuiError::WidgetNotFound(id.0))?;
            if !self.ui.is_visible(id) || spec.enabled == Some(false) {
                return Err(GuiError::Backend(format!(
                    "E2E widget {} is hidden or disabled",
                    id.0
                )));
            }
            if id == widget_id {
                target = Some(spec);
            }
            cursor = spec.parent;
        }
        target.ok_or(GuiError::WidgetNotFound(widget_id.0))
    }

    fn click(&mut self, element: &Element) -> GuiResult<()> {
        let spec = self.ensure_actionable(element.widget_id)?;
        if !matches!(spec.kind, WidgetKind::Button | WidgetKind::LinkLabel) {
            return Err(GuiError::UnsupportedWidget("e2e.click"));
        }
        self.validate_element(element)?;
        crate::ui::Backend::activate(self.ui.backend_mut(), element.widget_id)?;
        self.pump()?;
        Ok(())
    }

    fn type_text(&mut self, element: &Element, text: &str) -> GuiResult<()> {
        let spec = self.ensure_actionable(element.widget_id)?;
        if !matches!(spec.kind, WidgetKind::TextInput | WidgetKind::TextArea) {
            return Err(GuiError::UnsupportedWidget("e2e.type_text"));
        }
        self.validate_element(element)?;
        let (updated, caret) = self
            .ui
            .backend_mut()
            .e2e_type_text(element.widget_id, text)?;
        self.ui.set_text(element.widget_id, &updated)?;
        self.ui
            .set_text_selection(element.widget_id, caret, caret)?;
        self.pump()?;
        Ok(())
    }

    fn check(&mut self, element: &Element, checked: bool) -> GuiResult<()> {
        let spec = self.ensure_actionable(element.widget_id)?;
        if spec.kind != WidgetKind::Checkbox {
            return Err(GuiError::UnsupportedWidget("e2e.check"));
        }
        self.validate_element(element)?;
        self.ui
            .backend_mut()
            .e2e_check(element.widget_id, checked)?;
        self.ui.set_checked(element.widget_id, checked)?;
        self.pump()?;
        Ok(())
    }
}

/// A detached handle to one widget in a single driver session.
#[derive(Debug, Clone)]
pub struct Element {
    widget_id: WidgetId,
    session: Weak<()>,
    _thread_affine: PhantomData<Rc<()>>,
}

impl Element {
    /// Returns this element's shared widget identifier.
    pub fn id(&self) -> WidgetId {
        self.widget_id
    }

    /// Returns the shared model's text projection.
    pub fn text<B: E2eBackend, H>(&self, driver: &Driver<B, H>) -> GuiResult<String> {
        Ok(driver
            .validate_element(self)?
            .text
            .clone()
            .unwrap_or_default())
    }

    /// Returns the shared model's checked state.
    pub fn is_checked<B: E2eBackend, H>(&self, driver: &Driver<B, H>) -> GuiResult<bool> {
        Ok(driver.validate_element(self)?.checked.unwrap_or(false))
    }

    /// Activates a supported clickable widget.
    pub fn click<B: E2eBackend, H>(&self, driver: &mut Driver<B, H>) -> GuiResult<()>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        driver.click(self)
    }

    /// Inserts committed Unicode text at the current selection or caret.
    pub fn type_text<B: E2eBackend, H>(
        &self,
        driver: &mut Driver<B, H>,
        text: &str,
    ) -> GuiResult<()>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        driver.type_text(self, text)
    }

    /// Sets checkbox state idempotently.
    pub fn check<B: E2eBackend, H>(&self, driver: &mut Driver<B, H>, checked: bool) -> GuiResult<()>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        driver.check(self, checked)
    }

    /// Waits until the shared text projection equals `expected`.
    pub fn expect_text<B: E2eBackend, H>(
        &self,
        driver: &mut Driver<B, H>,
        expected: &str,
        options: WaitOptions,
    ) -> GuiResult<()>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        driver.wait_until(
            options,
            |driver| Ok(self.text(driver)?.as_str() == expected),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    type Handler = Box<dyn for<'a> FnMut(&'a mut Ui<MockBackend>, UiEvent) -> GuiResult<LoopFlow>>;

    fn driver() -> (Driver<MockBackend, Handler>, WidgetId, WidgetId) {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("main")).expect("window");
        let button = ui.create(WidgetKind::Button, Some("Save")).expect("button");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");
        (
            Driver::new(ui, Box::new(|_ui, _event| Ok(LoopFlow::Continue))),
            window,
            button,
        )
    }

    #[test]
    fn locators_cover_bindings_metadata_and_parent_scopes() {
        let (mut driver, window, button) = driver();
        driver.bind_name(button, "save").expect("bind name");
        driver
            .bind_test_id(button, "save-button")
            .expect("bind test id");

        assert_eq!(
            driver
                .expect_one(&Locator::name("save"))
                .expect("named button")
                .id(),
            button
        );
        assert_eq!(
            driver
                .expect_one(&Locator::test_id("save-button"))
                .expect("test id")
                .id(),
            button
        );
        assert_eq!(
            driver
                .expect_one(&Locator::role(AccessibleRole::Button, "Save"))
                .expect("role")
                .id(),
            button
        );
        assert_eq!(
            driver
                .find_all(&Locator::text("Save").in_window(Locator::id(window)))
                .expect("scoped query")
                .len(),
            1
        );
        assert_eq!(
            driver
                .find_all(&Locator::kind(WidgetKind::Button).child_of(Locator::id(window)))
                .expect("direct child query")
                .len(),
            1
        );
        assert_eq!(
            driver
                .find_all(&Locator::kind(WidgetKind::Button).descendant_of(Locator::id(window)))
                .expect("descendant query")
                .len(),
            1
        );
    }

    #[test]
    fn ambiguous_queries_error_and_find_all_is_sorted() {
        let (mut driver, window, first) = driver();
        let second = driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Save"))
            .expect("second button");
        driver
            .ui_mut()
            .attach(window, second)
            .expect("attach second");
        assert!(driver.find(&Locator::text("Save")).is_err());
        assert_eq!(
            driver
                .find_all(&Locator::kind(WidgetKind::Button))
                .expect("buttons")
                .iter()
                .map(Element::id)
                .collect::<Vec<_>>(),
            vec![first, second]
        );
        driver.bind_name(first, "save").expect("bind first name");
        assert!(driver.bind_name(second, "save").is_err());
    }

    #[test]
    fn click_delivers_the_normal_application_event() {
        let clicked = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&clicked);
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("main")).expect("window");
        let button = ui.create(WidgetKind::Button, Some("Save")).expect("button");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");
        let mut driver = Driver::new(
            ui,
            Box::new(move |_ui: &mut Ui<MockBackend>, event: UiEvent| {
                seen.borrow_mut().push(event);
                Ok(LoopFlow::Continue)
            }) as Handler,
        );
        driver
            .expect_one(&Locator::id(button))
            .expect("button")
            .click(&mut driver)
            .expect("click");
        assert_eq!(
            *clicked.borrow(),
            vec![UiEvent::Clicked { widget_id: button }]
        );
    }

    #[test]
    fn typing_inserts_at_the_unicode_character_selection_and_dispatches_event() {
        let mut ui = Ui::new(MockBackend::default());
        let input = ui
            .create(WidgetKind::TextInput, Some("aéz"))
            .expect("input");
        ui.set_text_selection(input, 1, 2)
            .expect("select character");
        let seen = Rc::new(RefCell::new(Vec::new()));
        let captured = Rc::clone(&seen);
        let mut driver = Driver::new(
            ui,
            Box::new(move |_ui: &mut Ui<MockBackend>, event: UiEvent| {
                captured.borrow_mut().push(event);
                Ok(LoopFlow::Continue)
            }) as Handler,
        );

        driver
            .expect_one(&Locator::id(input))
            .expect("input element")
            .type_text(&mut driver, "🙂")
            .expect("type text");
        assert_eq!(
            driver
                .expect_one(&Locator::id(input))
                .expect("input")
                .text(&driver),
            Ok("a🙂z".to_owned())
        );
        assert!(seen.borrow().iter().any(|event| {
            *event
                == UiEvent::TextChanged {
                    widget_id: input,
                    text: "a🙂z".to_owned(),
                }
        }));
    }

    #[test]
    fn checkbox_action_is_idempotent_and_observed_through_events() {
        let mut ui = Ui::new(MockBackend::default());
        let checkbox = ui
            .create(WidgetKind::Checkbox, Some("Enabled"))
            .expect("checkbox");
        ui.show(checkbox).expect("show checkbox");
        let events = Rc::new(RefCell::new(Vec::new()));
        let captured = Rc::clone(&events);
        let mut driver = Driver::new(
            ui,
            Box::new(move |_ui: &mut Ui<MockBackend>, event: UiEvent| {
                captured.borrow_mut().push(event);
                Ok(LoopFlow::Continue)
            }) as Handler,
        );
        let element = driver.expect_one(&Locator::id(checkbox)).expect("element");

        element.check(&mut driver, true).expect("check");
        element.check(&mut driver, true).expect("repeat check");
        assert!(element.is_checked(&driver).expect("checked state"));
        assert_eq!(
            *events.borrow(),
            vec![UiEvent::Toggled {
                widget_id: checkbox,
                checked: true,
            }]
        );
    }

    #[test]
    fn stale_foreign_and_timed_out_queries_fail_explicitly() {
        let (mut first, _window, button) = driver();
        let element = first.expect_one(&Locator::id(button)).expect("element");
        let (second, _, _) = driver();
        assert!(matches!(element.text(&second), Err(GuiError::Backend(_))));

        first.ui_mut().remove(button).expect("remove button");
        assert_eq!(
            element.text(&first),
            Err(GuiError::WidgetNotFound(button.0))
        );
        assert!(first.find(&Locator::kind(WidgetKind::Window)).is_ok());
        assert!(first
            .wait_for(
                &Locator::text("not present"),
                WaitOptions::new(Duration::from_millis(2)).poll_interval(Duration::from_millis(1)),
            )
            .is_err());
        assert!(first
            .wait_until(WaitOptions::new(Duration::ZERO), |_| Ok(false),)
            .is_err());
    }

    #[test]
    fn action_rejects_hidden_or_disabled_controls() {
        let (mut driver, _, button) = driver();
        driver.ui_mut().set_enabled(button, false).expect("disable");
        let element = driver.expect_one(&Locator::id(button)).expect("button");
        assert!(element.click(&mut driver).is_err());

        driver.ui_mut().set_enabled(button, true).expect("enable");
        driver.ui_mut().set_visible(button, false).expect("hide");
        assert!(element.click(&mut driver).is_err());
    }
}
