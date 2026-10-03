#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
#[path = "common/todo_board.rs"]
#[allow(dead_code)]
mod todo_board;
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn main() {
    use native_gui_rs::app::{self, App, AppFlow};
    use native_gui_rs::{Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};
    struct P(u32);
    impl<B: Backend> App<B> for P {
        fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
            match self.0 {
                0 => ui.create(WidgetKind::Window, Some("x")),
                1 => { use native_gui_rs::declarative::{DeclarativeUi, Node}; let mut n = Node::new(WidgetKind::Window).text("x"); ui.render(&mut n) }
                _ => Ok(todo_board::TodoBoard::build(ui)?.widgets.window),
            }
        }
        fn update(&mut self, _ui: &mut Ui<B>, _e: UiEvent) -> GuiResult<AppFlow> { Ok(AppFlow::Continue) }
    }
    let mode: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    eprintln!("result: {:?}", app::run(&std::env::args().nth(2).unwrap(), P(mode)));
}
#[cfg(not(all(target_os = "linux", feature = "gtk-backend")))]
fn main() {}
