//! In-process end-to-end test driver.
//!
//! This first implementation is gated by the `e2e` feature and currently
//! supports simulated Mock actions and capability-gated native actions.
//! Capture, dialogs, hardware input, and backend parity remain separate gates.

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

/// Compatibility bound for the driver; capabilities are supplied by `Backend`.
#[doc(hidden)]
pub trait E2eBackend: Backend + 'static {}
impl<B: Backend + 'static> E2eBackend for B {}

fn parse_key_chord(chord: &str) -> GuiResult<(String, bool, bool, bool)> {
    if chord.is_empty() {
        return Err(GuiError::Backend(
            "e2e.invalid_argument: key chord must not be empty".into(),
        ));
    }
    let parts: Vec<&str> = chord.split('+').map(str::trim).collect();
    let mut ctrl = false;
    let mut shift = false;
    let mut alt = false;
    let mut key = String::new();

    for (i, part) in parts.iter().enumerate() {
        if i == parts.len() - 1 && !part.is_empty() {
            key = (*part).to_owned();
        } else {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "shift" => shift = true,
                "alt" => alt = true,
                _ => {
                    if i == parts.len() - 1 {
                        key = (*part).to_owned();
                    } else {
                        return Err(GuiError::Backend(format!(
                            "e2e.invalid_argument: unknown modifier in key chord: {part}"
                        )));
                    }
                }
            }
        }
    }

    if key.is_empty() {
        return Err(GuiError::Backend(
            "e2e.invalid_argument: key chord has no main key".into(),
        ));
    }

    Ok((key, ctrl, shift, alt))
}

impl MockBackend {
    pub(crate) fn e2e_mock_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let new_text = {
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
            new_text
        };
        self.events.push_back(UiEvent::TextChanged {
            widget_id,
            text: new_text.clone(),
        });
        Ok(())
    }

    pub(crate) fn e2e_mock_check(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let changed = {
            let spec = self
                .created
                .get_mut(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            spec.ensure_property(WidgetProperty::Checked)?;
            let changed = spec.checked.unwrap_or(false) != checked;
            spec.checked = Some(checked);
            changed
        };
        if changed {
            self.events
                .push_back(UiEvent::Toggled { widget_id, checked });
        }
        Ok(())
    }

    pub(crate) fn e2e_mock_press(&mut self, widget_id: WidgetId, chord: &str) -> GuiResult<()> {
        let (key, ctrl, shift, alt) = parse_key_chord(chord)?;
        self.events.push_back(UiEvent::KeyDown {
            widget_id,
            key: key.clone(),
            ctrl,
            shift,
            alt,
        });
        if !ctrl && !alt && key.chars().count() == 1 {
            self.events.push_back(UiEvent::Char {
                widget_id,
                text: key.clone(),
            });
        }
        self.events.push_back(UiEvent::KeyUp {
            widget_id,
            key,
            ctrl,
            shift,
            alt,
        });
        Ok(())
    }

    pub(crate) fn e2e_mock_select(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let (selected_text, changed) = {
            let spec = self
                .created
                .get_mut(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            let old = spec.selected_index;
            spec.selected_index = Some(index);
            let item_text = spec.items.as_ref().and_then(|items| items.get(index)).cloned();
            (item_text, old != Some(index))
        };
        if changed {
            self.events.push_back(UiEvent::SelectionChanged {
                widget_id,
                selected: selected_text,
                index: Some(index),
            });
        }
        Ok(())
    }

    pub(crate) fn e2e_mock_select_text(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        let spec = self
            .created
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        spec.ensure_property(WidgetProperty::TextSelection)?;
        let len = spec.text.as_deref().unwrap_or_default().chars().count();
        if start > end || end > len {
            return Err(GuiError::Backend(
                "e2e.invalid_argument: text selection is out of bounds".into(),
            ));
        }
        spec.text_selection = Some((start, end));
        Ok(())
    }

    pub(crate) fn e2e_mock_set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let changed = {
            let spec = self
                .created
                .get_mut(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            spec.ensure_property(WidgetProperty::Value)?;
            if let Some(min) = spec.min {
                if value < min {
                    return Err(GuiError::Backend(format!(
                        "e2e.invalid_argument: value {value} is below min {min}"
                    )));
                }
            }
            if let Some(max) = spec.max {
                if value > max {
                    return Err(GuiError::Backend(format!(
                        "e2e.invalid_argument: value {value} is above max {max}"
                    )));
                }
            }
            let changed = spec.value != Some(value);
            spec.value = Some(value);
            changed
        };
        if changed {
            self.events.push_back(UiEvent::ValueChanged {
                widget_id,
                value,
            });
        }
        Ok(())
    }

    pub(crate) fn e2e_mock_scroll(
        &mut self,
        widget_id: WidgetId,
        _delta_x: f64,
        delta_y: f64,
    ) -> GuiResult<()> {
        let spec = self
            .created
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if matches!(
            spec.kind,
            WidgetKind::Container
                | WidgetKind::ListView
                | WidgetKind::TreeView
                | WidgetKind::TextArea
                | WidgetKind::DataGrid
        ) {
            let row_offset = (delta_y.round() as i32).max(0) as usize;
            self.scroll_anchors.insert(widget_id, row_offset);
            Ok(())
        } else {
            Err(GuiError::UnsupportedWidget("e2e.scroll"))
        }
    }

    pub(crate) fn e2e_mock_drag_to(
        &mut self,
        source_id: WidgetId,
        target_id: WidgetId,
    ) -> GuiResult<()> {
        if !self.created.contains_key(&source_id) {
            return Err(GuiError::WidgetNotFound(source_id.0));
        }
        if !self.created.contains_key(&target_id) {
            return Err(GuiError::WidgetNotFound(target_id.0));
        }
        self.events.push_back(UiEvent::DragStarted {
            widget_id: source_id,
            indices: vec![0],
        });
        self.events.push_back(UiEvent::Dropped {
            widget_id: target_id,
            target_index: 0,
            source_indices: vec![0],
        });
        Ok(())
    }

    pub(crate) fn e2e_mock_close(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let spec = self
            .created
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window
            && !matches!(
                spec.kind,
                WidgetKind::AlertDialog
                    | WidgetKind::FileChooserDialog
                    | WidgetKind::ColorDialog
                    | WidgetKind::FontDialog
            )
        {
            return Err(GuiError::UnsupportedWidget("e2e.close"));
        }
        if spec.close_guard == Some(true) {
            self.events.push_back(UiEvent::CloseRequested { widget_id });
        } else {
            self.events.push_back(UiEvent::WindowClosed { widget_id });
            self.shown.remove(&widget_id);
        }
        Ok(())
    }

    pub(crate) fn e2e_mock_value(&self, widget_id: WidgetId) -> GuiResult<i32> {
        let spec = self
            .created
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        spec.value.ok_or_else(|| {
            GuiError::Backend(format!("widget {} has no value", widget_id.0))
        })
    }
}

/// The input path actually exercised by an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Simulated,
    SemanticNative,
    HardwareNative,
}

/// Per-widget support for an E2E operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    Supported { mode: InputMode },
    Unsupported { reason: String },
}

/// Independently queried actions and observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Click,
    TypeText,
    Check,
    Text,
    Checked,
    Press,
    Select,
    SetValue,
    Scroll,
    DragTo,
    Close,
}

impl Operation {
    /// Stable identifier used by unsupported-operation errors.
    pub fn name(self) -> &'static str {
        match self {
            Self::Click => "e2e.click",
            Self::TypeText => "e2e.type_text",
            Self::Check => "e2e.check",
            Self::Text => "e2e.text",
            Self::Checked => "e2e.checked",
            Self::Press => "e2e.press",
            Self::Select => "e2e.select",
            Self::SetValue => "e2e.set_value",
            Self::Scroll => "e2e.scroll",
            Self::DragTo => "e2e.drag_to",
            Self::Close => "e2e.close",
        }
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
        Self::new(Duration::from_secs(5))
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
/// queries each backend's action and readback capabilities independently.
pub struct Driver<B: E2eBackend, H> {
    ui: Ui<B>,
    handler: H,
    names: HashMap<String, WidgetId>,
    test_ids: HashMap<String, WidgetId>,
    session: Rc<()>,
    requested_mode: Option<InputMode>,
    exited: bool,
}

impl<B: E2eBackend, H> Driver<B, H> {
    /// Creates a driver that owns `ui` and the application's event handler.
    pub fn new(ui: Ui<B>, handler: H) -> Self
    where
        H: FnMut(&mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        Self {
            ui,
            handler,
            names: HashMap::new(),
            test_ids: HashMap::new(),
            session: Rc::new(()),
            requested_mode: None,
            exited: false,
        }
    }

    /// Requires an exact input fidelity for subsequent actions; never downgrades.
    pub fn with_input_mode(mut self, mode: InputMode) -> Self {
        self.requested_mode = Some(mode);
        self
    }

    /// Queries support without performing input or changing widget state.
    pub fn capability(&self, element: &Element, operation: Operation) -> GuiResult<Capability> {
        self.validate_element(element)?;
        self.ui
            .backend()
            .e2e_capability(element.widget_id, operation)
    }

    fn require_operation(&self, element: &Element, operation: Operation) -> GuiResult<()> {
        self.ensure_running()?;
        match self.capability(element, operation)? {
            Capability::Supported { mode }
                if self
                    .requested_mode
                    .is_none_or(|requested| requested == mode) =>
            {
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget(operation.name())),
        }
    }

    fn ensure_running(&self) -> GuiResult<()> {
        if self.exited {
            Err(GuiError::Backend(
                "e2e.session: application handler exited".into(),
            ))
        } else {
            Ok(())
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
        self.ensure_running()?;
        let deadline = self.deadline(options)?;
        loop {
            if let Some(element) = self.find(locator)? {
                return Ok(element);
            }
            if Instant::now() >= deadline {
                return Err(GuiError::Backend(
                    "e2e.timeout: locator wait timed out".to_owned(),
                ));
            }
            self.pump()?;
            self.ensure_running()?;
            self.pause_until(deadline, options)?;
        }
    }

    /// Rechecks a predicate until it succeeds or its finite deadline expires.
    pub fn wait_until<F>(&mut self, options: WaitOptions, mut predicate: F) -> GuiResult<()>
    where
        H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
        F: FnMut(&mut Self) -> GuiResult<bool>,
    {
        self.ensure_running()?;
        let deadline = self.deadline(options)?;
        loop {
            if predicate(self)? {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(GuiError::Backend(
                    "e2e.timeout: predicate wait timed out".to_owned(),
                ));
            }
            self.pump()?;
            self.ensure_running()?;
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
        self.ensure_running()?;
        let start = Instant::now();
        let mut dispatched = 0;
        while dispatched < 64 && start.elapsed() < Duration::from_millis(5) {
            let Some(flow) = self.ui.e2e_dispatch_one(&mut self.handler)? else {
                break;
            };
            dispatched += 1;
            if flow == LoopFlow::Exit {
                self.exited = true;
                break;
            }
        }
        Ok(dispatched)
    }
}

impl<B: E2eBackend, H> Driver<B, H>
where
    H: for<'a> FnMut(&'a mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
{
    fn complete_action(&mut self, started: Instant) -> GuiResult<()> {
        loop {
            if started.elapsed() >= Duration::from_secs(5) {
                return Err(GuiError::Backend(
                    "e2e.timeout: action dispatch did not finish; input will not be replayed"
                        .into(),
                ));
            }
            if self.pump()? == 0 || self.exited {
                return Ok(());
            }
        }
    }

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
        let started = Instant::now();
        self.require_operation(element, Operation::Click)?;
        self.ensure_actionable(element.widget_id)?;
        self.ui.backend_mut().e2e_click(element.widget_id)?;
        self.complete_action(started)
    }

    fn type_text(&mut self, element: &Element, text: &str) -> GuiResult<()> {
        let started = Instant::now();
        self.require_operation(element, Operation::TypeText)?;
        self.ensure_actionable(element.widget_id)?;
        self.ui
            .backend_mut()
            .e2e_type_text(element.widget_id, text)?;
        self.complete_action(started)
    }

    fn check(&mut self, element: &Element, checked: bool) -> GuiResult<()> {
        let started = Instant::now();
        self.require_operation(element, Operation::Check)?;
        self.ensure_actionable(element.widget_id)?;
        self.ui
            .backend_mut()
            .e2e_check(element.widget_id, checked)?;
        self.complete_action(started)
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

    /// Reads current backend text; unavailable readback is an explicit error.
    pub fn text<B: E2eBackend, H>(&self, driver: &Driver<B, H>) -> GuiResult<String> {
        driver.require_operation(self, Operation::Text)?;
        driver.ui.backend().e2e_text(self.widget_id)
    }

    /// Reads current backend checked state.
    pub fn is_checked<B: E2eBackend, H>(&self, driver: &Driver<B, H>) -> GuiResult<bool> {
        driver.require_operation(self, Operation::Checked)?;
        driver.ui.backend().e2e_checked(self.widget_id)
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

    /// Waits until live backend text equals `expected`.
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

    #[test]
    fn fidelity_refusal_has_no_side_effect_and_unknown_queries_error() {
        let (driver, _, button) = driver();
        let element = driver.expect_one(&Locator::id(button)).unwrap();
        let mut driver = driver.with_input_mode(InputMode::HardwareNative);
        assert_eq!(
            element.click(&mut driver),
            Err(GuiError::UnsupportedWidget("e2e.click"))
        );
        assert!(driver.ui().backend().events.is_empty());
        assert_eq!(
            driver
                .ui()
                .backend()
                .e2e_capability(WidgetId(u64::MAX), Operation::Click),
            Err(GuiError::WidgetNotFound(u64::MAX))
        );
        assert!(matches!(
            driver.capability(&element, Operation::Press).unwrap(),
            Capability::Unsupported { .. }
        ));
    }

    #[test]
    fn wait_pump_is_bounded_when_handler_continually_enqueues_work() {
        let mut ui = Ui::new(MockBackend::default());
        let button = ui.create(WidgetKind::Button, Some("again")).unwrap();
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: button });
        let mut driver = Driver::new(ui, move |ui: &mut Ui<MockBackend>, _event| {
            ui.backend_mut()
                .push_event(UiEvent::Clicked { widget_id: button });
            Ok(LoopFlow::Continue)
        });
        let start = Instant::now();
        assert!(driver
            .wait_until(WaitOptions::new(Duration::from_millis(10)), |_| Ok(false))
            .is_err());
        assert!(start.elapsed() < Duration::from_secs(1));
        assert!(!driver.ui().backend().events.is_empty());
    }

    #[test]
    fn handler_exit_stops_future_input_and_observation() {
        let mut ui = Ui::new(MockBackend::default());
        let button = ui.create(WidgetKind::Button, Some("Exit")).unwrap();
        let mut driver = Driver::new(ui, |_ui: &mut Ui<MockBackend>, _event| Ok(LoopFlow::Exit));
        let element = driver.expect_one(&Locator::id(button)).unwrap();
        element.click(&mut driver).unwrap();
        assert!(matches!(
            element.click(&mut driver),
            Err(GuiError::Backend(_))
        ));
        assert!(matches!(element.text(&driver), Err(GuiError::Backend(_))));
    }

    #[test]
    fn action_drains_multiple_bounded_slices_in_fifo_order() {
        let mut ui = Ui::new(MockBackend::default());
        let button = ui.create(WidgetKind::Button, Some("Run")).unwrap();
        for index in 0..130 {
            ui.backend_mut().push_event(UiEvent::ValueChanged {
                widget_id: button,
                value: index,
            });
        }
        let events = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&events);
        let mut driver = Driver::new(ui, move |_ui, event| {
            seen.borrow_mut().push(event);
            Ok(LoopFlow::Continue)
        });
        let element = driver.expect_one(&Locator::id(button)).unwrap();
        element.click(&mut driver).unwrap();
        assert_eq!(events.borrow().len(), 131);
        assert_eq!(events.borrow()[130], UiEvent::Clicked { widget_id: button });
        for index in 0..130 {
            assert_eq!(
                events.borrow()[index],
                UiEvent::ValueChanged {
                    widget_id: button,
                    value: index as i32
                }
            );
        }
        assert!(driver.ui().backend().events.is_empty());
    }
}
