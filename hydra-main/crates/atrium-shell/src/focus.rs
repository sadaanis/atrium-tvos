//! Single authoritative focus engine for `AtriumShell`.
//!
//! Hard invariant: at most ONE `FocusId` is active across the entire shell at any
//! moment. Modals and drawers push the prior `FocusId` onto a stack so dismissing
//! with `B` / `Escape` restores the exact prior control without ever stranding focus.

/// Stable semantic identifier for a focusable UI node.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FocusId(pub String);

impl FocusId {
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// Coordinates single-owner controller focus and modal/drawer return stacks.
#[derive(Debug, Clone)]
pub struct FocusCoordinator {
    active: FocusId,
    modal_stack: Vec<FocusId>,
}

impl Default for FocusCoordinator {
    fn default() -> Self {
        Self::new("home:hero")
    }
}

impl FocusCoordinator {
    #[must_use]
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            active: FocusId::new(initial),
            modal_stack: Vec::new(),
        }
    }

    /// Returns the single currently focused identifier.
    #[must_use]
    pub fn active(&self) -> &FocusId {
        &self.active
    }

    /// Returns `true` if and only if `id` is the single focused node.
    #[must_use]
    pub fn is_focused(&self, id: &str) -> bool {
        self.active.0 == id
    }

    /// Moves focus directly to `id` (never leaves focus unset).
    pub fn set(&mut self, id: impl Into<String>) {
        self.active = FocusId::new(id);
    }

    /// Pushes current focus onto the modal stack and moves focus into the modal/drawer.
    pub fn push_modal(&mut self, modal_initial: impl Into<String>) {
        let prev = std::mem::replace(&mut self.active, FocusId::new(modal_initial));
        self.modal_stack.push(prev);
    }

    /// Pops the modal stack and restores the exact prior focus node.
    /// Returns `true` if a prior node was restored.
    pub fn pop_modal(&mut self) -> bool {
        if let Some(prev) = self.modal_stack.pop() {
            self.active = prev;
            true
        } else {
            false
        }
    }

    /// Clears modal stack and sets focus directly (e.g. top-level route change).
    pub fn reset_to(&mut self, id: impl Into<String>) {
        self.modal_stack.clear();
        self.active = FocusId::new(id);
    }

    #[must_use]
    pub fn modal_depth(&self) -> usize {
        self.modal_stack.len()
    }

    #[must_use]
    pub fn has_modal(&self) -> bool {
        !self.modal_stack.is_empty()
    }

    /// Counts how many IDs in `candidate_ids` are currently focused (strictly `<= 1`
    /// whenever `candidate_ids` contains unique IDs).
    #[must_use]
    pub fn active_count_in(&self, candidate_ids: &[&str]) -> usize {
        candidate_ids
            .iter()
            .filter(|id| self.is_focused(id))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_single_active_focus_and_restores_exact_prior_id() {
        let mut fc = FocusCoordinator::new("home:hero");
        assert!(fc.is_focused("home:hero"));
        assert!(!fc.is_focused("home:store"));
        assert!(!fc.has_modal());

        fc.set("home:quick:steam");
        assert!(fc.is_focused("home:quick:steam"));
        assert!(!fc.is_focused("home:hero"));

        fc.push_modal("overlay:dock:performance");
        assert_eq!(fc.modal_depth(), 1);
        assert!(fc.has_modal());
        assert!(fc.is_focused("overlay:dock:performance"));
        assert!(!fc.is_focused("home:quick:steam"));

        fc.push_modal("party:mute");
        assert_eq!(fc.modal_depth(), 2);
        assert!(fc.is_focused("party:mute"));

        assert!(fc.pop_modal());
        assert!(fc.is_focused("overlay:dock:performance"));
        assert!(fc.pop_modal());
        assert!(fc.is_focused("home:quick:steam"));
        assert!(!fc.pop_modal());
        assert!(fc.is_focused("home:quick:steam"));
    }

    #[test]
    fn single_ring_invariant_holds_across_settings_and_modals() {
        let mut fc = FocusCoordinator::new("settings:cat:0");
        let settings_ids = [
            "settings:cat:0",
            "settings:cat:1",
            "settings:subtab:0",
            "settings:subtab:1",
            "settings:upscaler:0",
            "settings:upscaler:1",
            "settings:upscaler:2",
        ];
        assert_eq!(fc.active_count_in(&settings_ids), 1);

        fc.set("settings:upscaler:1");
        assert_eq!(fc.active_count_in(&settings_ids), 1);

        fc.push_modal("modal:trophies:close");
        assert_eq!(fc.active_count_in(&settings_ids), 0);
        assert_eq!(
            fc.active_count_in(&["modal:trophies:sync", "modal:trophies:close"]),
            1
        );

        assert!(fc.pop_modal());
        assert_eq!(fc.active_count_in(&settings_ids), 1);
        assert!(fc.is_focused("settings:upscaler:1"));
    }
}
