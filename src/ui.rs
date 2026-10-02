use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::backend::Backend;
use crate::error::{GuiError, GuiResult};
use crate::widgets::{WidgetId, WidgetKind, WidgetSpec};
use crate::events::UiEvent;

// B-521 implemented for core UI
