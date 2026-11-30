pub mod paint;
pub mod vehicles;
pub mod weapons;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    fn unique<T: std::hash::Hash + Eq>(items: impl IntoIterator<Item = T>) -> bool {
        let mut seen = HashSet::new();
        items.into_iter().all(|i| seen.insert(i))
    }

    #[test]
    fn vehicles_are_unique_and_have_a_kind() {
        use crate::vehicles::*;
        assert!(unique(MODELS.iter().map(|m| m.id)));
        assert!(unique(MODELS.iter().map(|m| m.name)));
        assert!(MODELS
            .iter()
            .all(|m| (m.kind as usize) < KINDS.len() && !m.name.is_empty() && m.name == m.name.to_uppercase()));
        assert!(MODELS.iter().any(|m| m.kind == PLANE) && MODELS.iter().any(|m| m.kind == HELI));
    }

    #[test]
    fn weapons_and_ammo_are_unique() {
        use crate::weapons::*;
        assert!(unique(WEAPONS.iter().map(|w| w.label)));
        assert!(unique(WEAPONS.iter().map(|w| w.name)));
        assert!(unique(AMMO.iter().map(|a| a.1)));
        assert!(unique(AMMO.iter().map(|a| a.0)));
    }

    #[test]
    fn paints_are_unique() {
        use crate::paint::*;
        assert!(unique(PRIMARY.iter().map(|p| p.item)));
        assert!(unique(PRIMARY.iter().map(|p| p.name)));
        assert!(unique(SECONDARY.iter()));
        assert!(unique(FINISH.iter()));
    }
}
