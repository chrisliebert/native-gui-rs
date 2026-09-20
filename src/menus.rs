#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuItemId(pub u64);

/// Identifier of a radio group minted by [`MenuItemStates::declare_group`]
/// (CAP-027, B-278).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct MenuGroupId(pub(crate) u64);

/// Why a radio-group declaration was refused; a refusal changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuGroupError {
    /// A radio group needs at least one member.
    Empty,
    /// The same item appears twice in one declaration.
    Duplicate(MenuItemId),
    /// The item already belongs to another radio group.
    AlreadyGrouped(MenuItemId),
}

impl std::fmt::Display for MenuGroupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "a radio group needs at least one menu item"),
            Self::Duplicate(id) => {
                write!(f, "menu item {} appears twice in the radio group", id.0)
            }
            Self::AlreadyGrouped(id) => {
                write!(f, "menu item {} already belongs to a radio group", id.0)
            }
        }
    }
}

/// The shared checked/radio state for menu items (CAP-027, B-278).
///
/// Menus are action ids, so state lives on the **item**, never on a widget.
/// `Ui` owns one of these, mirrors the values into the lane through
/// `Backend::set_menu_item_checked`, and applies the radio-exclusive rule so
/// every lane behaves the same; the pure rule lives here so Mock's user
/// injector and the unit tests share it.
#[derive(Debug, Default, Clone)]
pub(crate) struct MenuItemStates {
    checked: std::collections::HashMap<MenuItemId, bool>,
    member_of: std::collections::HashMap<MenuItemId, MenuGroupId>,
    members: std::collections::HashMap<MenuGroupId, Vec<MenuItemId>>,
    next_group: u64,
}

impl MenuItemStates {
    /// Declares `item_ids` as one radio group (declaration order is kept for
    /// deterministic change lists). Validation is non-destructive: an empty,
    /// duplicated, or already-grouped declaration changes nothing.
    pub(crate) fn declare_group(&mut self, item_ids: &[MenuItemId]) -> Result<(), MenuGroupError> {
        if item_ids.is_empty() {
            return Err(MenuGroupError::Empty);
        }
        for (index, item_id) in item_ids.iter().enumerate() {
            if item_ids[..index].contains(item_id) {
                return Err(MenuGroupError::Duplicate(*item_id));
            }
            if self.member_of.contains_key(item_id) {
                return Err(MenuGroupError::AlreadyGrouped(*item_id));
            }
        }
        let group = MenuGroupId(self.next_group);
        self.next_group = self.next_group.saturating_add(1);
        for item_id in item_ids {
            self.member_of.insert(*item_id, group);
        }
        self.members.insert(group, item_ids.to_vec());
        Ok(())
    }

    /// Keeps the first checked member in declaration order and unchecks the
    /// rest; returns every item whose state changed, in declaration order.
    pub(crate) fn enforce_single_checked(&mut self, item_ids: &[MenuItemId]) -> Vec<MenuItemId> {
        let mut changed = Vec::new();
        let mut seen_checked = false;
        for item_id in item_ids {
            if self.is_checked(*item_id) {
                if seen_checked {
                    self.checked.insert(*item_id, false);
                    changed.push(*item_id);
                } else {
                    seen_checked = true;
                }
            }
        }
        changed
    }

    /// Sets the item's checked state and, for a radio member, unchecks its
    /// peers. Returns every item whose state actually changed — the item
    /// first, then peers in declaration order — so callers only forward real
    /// differences to the lane (the `toolbar::set_tool_state` rule).
    pub(crate) fn set_checked(&mut self, item_id: MenuItemId, checked: bool) -> Vec<MenuItemId> {
        let mut changed = Vec::new();
        if checked {
            if !self.is_checked(item_id) {
                changed.push(item_id);
            }
            self.checked.insert(item_id, true);
            if let Some(group) = self.member_of.get(&item_id).copied() {
                let peers = self.members.get(&group).cloned().unwrap_or_default();
                for peer in peers {
                    if peer != item_id && self.is_checked(peer) {
                        self.checked.insert(peer, false);
                        changed.push(peer);
                    }
                }
            }
        } else if self.is_checked(item_id) {
            self.checked.insert(item_id, false);
            changed.push(item_id);
        }
        changed
    }

    pub(crate) fn is_checked(&self, item_id: MenuItemId) -> bool {
        self.checked.get(&item_id).copied().unwrap_or(false)
    }

    /// Whether the item belongs to a radio group (the `radio` hint the lanes
    /// receive so Win32 can draw `MF_RADIOCHECK`).
    pub(crate) fn is_radio(&self, item_id: MenuItemId) -> bool {
        self.member_of.contains_key(&item_id)
    }

    /// Drops an item's state and group membership; called when a lane
    /// removes the item, so a reused id never inherits a stale check.
    pub(crate) fn forget(&mut self, item_id: MenuItemId) {
        self.checked.remove(&item_id);
        if let Some(group) = self.member_of.remove(&item_id) {
            if let Some(members) = self.members.get_mut(&group) {
                members.retain(|id| *id != item_id);
                if members.is_empty() {
                    self.members.remove(&group);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_checked_reports_only_real_changes() {
        let mut states = MenuItemStates::default();
        let item = MenuItemId(1);
        assert!(!states.is_checked(item));

        assert_eq!(states.set_checked(item, true), vec![item]);
        assert!(states.is_checked(item));
        // Idempotent: a repeated programmatic set forwards nothing.
        assert!(states.set_checked(item, true).is_empty());

        assert_eq!(states.set_checked(item, false), vec![item]);
        assert!(!states.is_checked(item));
        assert!(states.set_checked(item, false).is_empty());
    }

    #[test]
    fn checking_a_radio_member_unchecks_its_peers() {
        let mut states = MenuItemStates::default();
        let (a, b, c) = (MenuItemId(1), MenuItemId(2), MenuItemId(3));
        states.declare_group(&[a, b, c]).expect("group declares");

        assert_eq!(states.set_checked(a, true), vec![a]);
        assert!(states.is_radio(a) && states.is_radio(c));

        // The changed list is the owner first, then peers in declaration order.
        assert_eq!(states.set_checked(c, true), vec![c, a]);
        assert!(!states.is_checked(a));
        assert!(states.is_checked(c));
        assert!(!states.is_checked(b));
    }

    #[test]
    fn radio_checking_is_stable_when_the_owner_is_already_checked() {
        let mut states = MenuItemStates::default();
        let (a, b) = (MenuItemId(1), MenuItemId(2));
        states.declare_group(&[a, b]).expect("group declares");
        states.set_checked(a, true);

        // Only the peer changes; the owner stays checked.
        assert_eq!(states.set_checked(a, true), Vec::<MenuItemId>::new());
    }

    #[test]
    fn declare_group_rejects_bad_declarations_without_mutating() {
        let mut states = MenuItemStates::default();
        let (a, b) = (MenuItemId(1), MenuItemId(2));

        assert_eq!(states.declare_group(&[]), Err(MenuGroupError::Empty));
        assert_eq!(
            states.declare_group(&[a, a]),
            Err(MenuGroupError::Duplicate(a))
        );

        states.declare_group(&[a, b]).expect("first group declares");
        assert_eq!(
            states.declare_group(&[a]),
            Err(MenuGroupError::AlreadyGrouped(a))
        );
        // A rejected declaration leaves the existing membership intact.
        assert!(states.is_radio(a) && states.is_radio(b));
    }

    #[test]
    fn enforce_single_checked_keeps_the_first_checked_member() {
        let mut states = MenuItemStates::default();
        let (a, b, c) = (MenuItemId(1), MenuItemId(2), MenuItemId(3));
        states.declare_group(&[a, b, c]).expect("group declares");
        // Both checked through the raw map (as if declared after the fact).
        states.checked.insert(a, true);
        states.checked.insert(c, true);

        assert_eq!(states.enforce_single_checked(&[a, b, c]), vec![c]);
        assert!(states.is_checked(a));
        assert!(!states.is_checked(c));
    }

    #[test]
    fn forget_drops_state_and_membership() {
        let mut states = MenuItemStates::default();
        let (a, b) = (MenuItemId(1), MenuItemId(2));
        states.declare_group(&[a, b]).expect("group declares");
        states.set_checked(a, true);

        states.forget(a);
        assert!(!states.is_checked(a));
        assert!(!states.is_radio(a));
        // The surviving member is on its own: checking it changes only itself.
        assert_eq!(states.set_checked(b, true), vec![b]);

        // Forgetting every member drops the empty group entirely.
        states.forget(b);
        assert!(!states.is_radio(b));
    }

    #[test]
    fn group_error_messages_name_the_item() {
        let message = MenuGroupError::AlreadyGrouped(MenuItemId(7)).to_string();
        assert!(message.contains("7"), "{message}");
        assert!(MenuGroupError::Empty.to_string().contains("at least one"));
    }
}
