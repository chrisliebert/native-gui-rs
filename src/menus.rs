/// Opaque identifier for a menu container created by [`crate::Ui::create_menu`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuId(pub u64);

/// Opaque identifier for a menu item created by [`crate::Ui::add_menu_item`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuItemId(pub u64);