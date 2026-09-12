use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiError {
    WidgetNotFound(u64),
    InvalidParentChild {
        parent: u64,
        child: u64,
    },
    UnsupportedWidget(&'static str),
    /// The backend does not implement the requested capability yet (for
    /// example a native accessibility bridge). The payload names the
    /// capability; callers should degrade gracefully rather than treat this
    /// as a programming error.
    UnsupportedCapability(String),
    Backend(String),
}

impl Display for GuiError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            GuiError::WidgetNotFound(id) => write!(f, "Widget not found: {id}"),
            GuiError::InvalidParentChild { parent, child } => {
                write!(
                    f,
                    "Invalid parent-child relationship: parent={parent}, child={child}"
                )
            }
            GuiError::UnsupportedWidget(kind) => write!(f, "Unsupported widget type: {kind}"),
            GuiError::UnsupportedCapability(capability) => {
                write!(f, "Unsupported capability: {capability}")
            }
            GuiError::Backend(msg) => write!(f, "Backend error: {msg}"),
        }
    }
}

impl std::error::Error for GuiError {}

pub type GuiResult<T> = Result<T, GuiError>;
