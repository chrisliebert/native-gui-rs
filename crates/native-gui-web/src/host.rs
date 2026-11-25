//! Browser host bridge and cooperative host runner.
//!
//! The application's rendering backend stays [`WebBackend`](crate::WebBackend):
//! it owns the DOM, the `Ui`, and event dispatch. An [`AppHost`] supplies
//! application services. The page installs a host object on
//! `window.nativeGuiHost`; this module adapts it to [`AppHost`] and drives a
//! [`HostRunner`] from `requestAnimationFrame`.
//!
//! The host object contract is deliberately small and transport-free:
//!
//! ```text
//! window.nativeGuiHost = {
//!   mode: "standalone" | "fullstack",
//!   operations: ["demo.double", ...],
//!   label: "local" | "orders-mcp" | ...,
//!   invoke: (op, argsJson) => Promise<string> | string,
//! };
//! ```
//!
//! `argsJson` and the resolved string are JSON text. The same page object can
//! be a local implementation, a BFF client, or an MCP Streamable-HTTP client;
//! the Rust application does not change. When no host is installed,
//! [`js_host`] returns `None` and the application can fall back to
//! [`LocalHost`](native_gui_host::LocalHost).

#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;
use std::rc::Rc;

use native_gui_core::events::UiEvent;
use native_gui_core::ui::{LoopFlow, Ui};
use native_gui_host::{
    AppHost, HostCall, HostCapabilities, HostError, HostFuture, HostRunner, HostSpawn,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

use crate::WebBackend;

pub use native_gui_host::{
    apply_host_commands, FrameOutcome, HostCommand, HostContext, HostQueue, HostResponse,
    LocalHost, MockHost,
};

#[cfg(target_arch = "wasm32")]
mod js_impl {
    use super::*;
    use js_sys::{Array, Function, Promise, Reflect};
    use native_gui_host::HostMode;
    use wasm_bindgen::JsValue;
    use wasm_bindgen_futures::JsFuture;

    /// A host object supplied by the page.
    pub struct JsHost {
        object: JsValue,
    }

    impl JsHost {
        /// Reads `window.nativeGuiHost`, if present.
        pub fn from_window() -> Option<Self> {
            let window = web_sys::window()?;
            let object = Reflect::get(&window, &JsValue::from_str("nativeGuiHost")).ok()?;
            Self::from_object(object)
        }

        /// Wraps an already-resolved host object.
        pub fn from_object(object: JsValue) -> Option<Self> {
            if object.is_undefined() || object.is_null() {
                return None;
            }
            Some(Self { object })
        }

        fn string(&self, key: &str) -> Option<String> {
            Reflect::get(&self.object, &JsValue::from_str(key))
                .ok()?
                .as_string()
        }

        fn string_array(&self, key: &str) -> Vec<String> {
            let Ok(value) = Reflect::get(&self.object, &JsValue::from_str(key)) else {
                return Vec::new();
            };
            if !Array::is_array(&value) {
                return Vec::new();
            }
            Array::from(&value)
                .iter()
                .filter_map(|item| item.as_string())
                .collect()
        }
    }

    impl AppHost for JsHost {
        fn capabilities(&self) -> HostCapabilities {
            let mode = match self.string("mode").as_deref() {
                Some("fullstack") => HostMode::FullStack,
                _ => HostMode::Standalone,
            };
            let mut capabilities =
                HostCapabilities::with_operations(mode, self.string_array("operations"));
            capabilities.label = self.string("label");
            capabilities
        }

        fn invoke(&self, call: HostCall) -> HostFuture {
            let object = self.object.clone();
            Box::pin(async move {
                let invoke = Reflect::get(&object, &JsValue::from_str("invoke"))
                    .map_err(|error| HostError::transport(format!("{error:?}")))?
                    .dyn_into::<Function>()
                    .map_err(|_| HostError::transport("nativeGuiHost.invoke is not a function"))?;

                let result = invoke
                    .call2(
                        &object,
                        &JsValue::from_str(&call.op),
                        &JsValue::from_str(&call.args),
                    )
                    .map_err(|error| HostError::transport(format!("{error:?}")))?;

                let value = if result.is_instance_of::<Promise>() {
                    JsFuture::from(result.dyn_into::<Promise>().map_err(|_| {
                        HostError::transport("nativeGuiHost.invoke returned an invalid Promise")
                    })?)
                    .await
                    .map_err(|error| HostError::transport(format!("{error:?}")))?
                } else {
                    result
                };

                value
                    .as_string()
                    .ok_or_else(|| HostError::transport("host result must be a JSON string"))
            })
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use js_impl::JsHost;

/// Host stub used when the crate is compiled for a non-browser target.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, Default)]
pub struct JsHost;

#[cfg(not(target_arch = "wasm32"))]
impl JsHost {
    /// Always `None` off the browser.
    pub fn from_window() -> Option<Self> {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl AppHost for JsHost {
    fn capabilities(&self) -> HostCapabilities {
        HostCapabilities::standalone()
    }

    fn invoke(&self, call: HostCall) -> HostFuture {
        Box::pin(async move { Err(HostError::unsupported(&call.op)) })
    }
}

/// Returns the page-supplied host, if one is installed.
pub fn js_host() -> Option<Rc<dyn AppHost>> {
    #[cfg(target_arch = "wasm32")]
    {
        JsHost::from_window().map(|host| Rc::new(host) as Rc<dyn AppHost>)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

fn web_spawner() -> HostSpawn {
    #[cfg(target_arch = "wasm32")]
    {
        Rc::new(wasm_bindgen_futures::spawn_local)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Rc::new(native_gui_host::inline_spawn)
    }
}

/// Runs a web application with an application host.
///
/// The runner drains DOM events through `Ui::dispatch_events_with` (preserving
/// pre-dispatch, layout flush, async commands, and registered callbacks), then
/// applies host-command results, then yields to the browser for the next
/// animation frame. Host calls never block and never touch the `Ui`.
pub fn run_web_with_host<F>(ui: Ui<WebBackend>, host: Rc<dyn AppHost>, update_fn: F)
where
    F: FnMut(&mut Ui<WebBackend>, UiEvent, &HostContext) -> LoopFlow + 'static,
{
    let runner = HostRunner::with_spawner(ui, host, web_spawner(), update_fn);

    #[cfg(target_arch = "wasm32")]
    {
        run_raf(runner);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = run_until_idle(runner);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_until_idle<F>(mut runner: HostRunner<WebBackend, F>) -> native_gui_core::GuiResult<()>
where
    F: FnMut(&mut Ui<WebBackend>, UiEvent, &HostContext) -> LoopFlow,
{
    for _ in 0..16 {
        let outcome = runner.tick()?;
        if outcome.exited || (outcome.dispatched == 0 && outcome.applied == 0) {
            break;
        }
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn run_raf<F>(mut runner: HostRunner<WebBackend, F>)
where
    F: FnMut(&mut Ui<WebBackend>, UiEvent, &HostContext) -> LoopFlow + 'static,
{
    type RafCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;
    let f: RafCallback = Rc::new(RefCell::new(None));
    let g = f.clone();

    *g.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        let exited = match runner.tick() {
            Ok(outcome) => outcome.exited,
            Err(_) => true,
        };
        if exited {
            return;
        }
        if let Some(window) = web_sys::window() {
            if let Some(ref callback) = *f.borrow() {
                let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
            }
        }
    }) as Box<dyn FnMut()>));

    if let Some(window) = web_sys::window() {
        if let Some(ref callback) = *g.borrow() {
            let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
        }
    }
}

/// Mounts and runs a small host-service demo.
///
/// The page may install `window.nativeGuiHost` before calling this function;
/// otherwise the demo falls back to an in-process [`LocalHost`]. The same
/// function therefore demonstrates both standalone and full-stack mode.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn start_web_host_demo() -> Result<(), wasm_bindgen::JsValue> {
    use native_gui_core::widgets::{ContainerDirection, WidgetKind};

    let mut ui = Ui::new(WebBackend::new());

    let window = ui
        .create(WidgetKind::Window, Some("Native GUI Host Demo"))
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    let container = ui
        .create(WidgetKind::Container, None)
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    let _ = ui.set_container_gap(container, 12);
    let _ = ui.set_container_padding(container, 16);
    let _ = ui.attach(window, container);

    let title = ui
        .create(WidgetKind::Label, Some("Host service demo"))
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    let hint = ui
        .create(
            WidgetKind::Label,
            Some("The page may provide a local JS host, a BFF, or an MCP adapter."),
        )
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    #[cfg(feature = "widgets-text")]
    let input = ui
        .create(WidgetKind::TextInput, Some("21"))
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    #[cfg(not(feature = "widgets-text"))]
    let input = ui
        .create(WidgetKind::Label, Some("21"))
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    let button = ui
        .create(WidgetKind::Button, Some("Double with host"))
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;
    let status = ui
        .create(WidgetKind::Label, Some("starting…"))
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))?;

    for widget in [title, hint, input, button, status] {
        let _ = ui.attach(container, widget);
    }
    let _ = ui.show(window);

    let host: Rc<dyn AppHost> = js_host().unwrap_or_else(|| {
        Rc::new(LocalHost::new().with_operation("demo.double", |args| {
            let value = HostCall::value_from_args(args)
                .ok_or_else(|| HostError::invalid("expected {\"value\": <integer>}"))?;
            Ok((value * 2).to_string())
        }))
    });

    let capabilities = host.capabilities();
    let mode = capabilities.mode.as_str();
    let provider = capabilities.label.as_deref().unwrap_or("anonymous");
    let _ = ui.set_text(status, &format!("{mode} host: {provider}"));

    if !capabilities.supports("demo.double") {
        let _ = ui.set_enabled(button, false);
        let _ = ui.set_text(status, "host does not expose `demo.double`");
    }

    run_web_with_host(ui, host, move |ui, event, context| {
        if matches!(event, UiEvent::Clicked { widget_id } if widget_id == button) {
            let text = ui
                .widget(input)
                .and_then(|spec| spec.text.clone())
                .unwrap_or_default();
            let value = match text.trim().parse::<i64>() {
                Ok(value) => value,
                Err(_) => {
                    let _ = ui.set_text(status, "enter an integer first");
                    return LoopFlow::Continue;
                }
            };
            context.invoke(
                HostCall::with_value("demo.double", value),
                move |response| {
                    let text = match response {
                        Ok(json) => format!("host result: {json}"),
                        Err(error) => format!("host error: {error}"),
                    };
                    vec![HostCommand::SetText {
                        widget: status,
                        text,
                    }]
                },
            );
        }
        LoopFlow::Continue
    });

    Ok(())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn no_js_host_off_browser() {
        assert!(js_host().is_none());
    }

    #[test]
    fn non_browser_stub_reports_standalone() {
        let host = JsHost;
        assert_eq!(
            host.capabilities().mode,
            native_gui_host::HostMode::Standalone
        );
    }
}
