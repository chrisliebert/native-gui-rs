//! Minimal iced comparator app (BIZ-003, B-194).
//!
//! Renders one empty window titled `Benchmark Comparator` so release binary
//! size, time-to-window, and post-show working set are comparable with the
//! native-gui-rs `gui_widget_window` example (same bare-window shape).

fn main() -> iced::Result {
    iced::application("Benchmark Comparator", update, view).run()
}

#[derive(Default)]
struct App;

#[derive(Debug, Clone)]
enum Message {}

fn update(_app: &mut App, _message: Message) {}

fn view(_app: &App) -> iced::Element<'_, Message> {
    iced::widget::text("").into()
}
