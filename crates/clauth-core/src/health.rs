//! Finds weak and reused passwords. Runs where the secrets already are and
//! reports only item ids, never password material.

use crate::generator::estimate_entropy_bits;
use crate::vault::{ItemKind, VaultData};
use serde::Serialize;
use std::collections::HashMap;
use uuid::Uuid;

/// Below this estimate, or shorter than [`MIN_LENGTH`], a password is weak.
const MIN_ENTROPY_BITS: f64 = 50.0;
const MIN_LENGTH: usize = 10;

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct HealthReport {
    /// Logins that were checked.
    pub checked: usize,
    pub weak: Vec<Uuid>,
    /// Each inner list shares one password.
    pub reused: Vec<Vec<Uuid>>,
}

pub fn assess(data: &VaultData) -> HealthReport {
    let mut report = HealthReport::default();
    let mut by_password: HashMap<&str, Vec<Uuid>> = HashMap::new();
    for item in &data.items {
        if item.kind != ItemKind::Login || item.is_trashed() {
            continue;
        }
        let Some(password) = item.password.as_deref().filter(|p| !p.is_empty()) else {
            continue;
        };
        report.checked += 1;
        if password.chars().count() < MIN_LENGTH
            || estimate_entropy_bits(password) < MIN_ENTROPY_BITS
        {
            report.weak.push(item.id);
        }
        by_password.entry(password).or_default().push(item.id);
    }
    report.reused = by_password.into_values().filter(|g| g.len() > 1).collect();
    report.reused.sort_by_key(|g| std::cmp::Reverse(g.len()));
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::VaultItem;

    fn login(password: &str) -> VaultItem {
        let mut item = VaultItem::new(ItemKind::Login, "x", 1);
        item.password = Some(password.into());
        item
    }

    #[test]
    fn reports_weak_and_reused_ignoring_trash() {
        let strong = "V7#qLm2!xRt9@pWz4$kD";
        let weak = login("abc123");
        let first = login(strong);
        let second = login(strong);
        let mut trashed = login(strong);
        trashed.deleted_at = Some(2);
        let data = VaultData {
            items: vec![weak.clone(), first.clone(), second.clone(), trashed],
            ..VaultData::default()
        };

        let report = assess(&data);
        assert_eq!(report.checked, 3);
        assert_eq!(report.weak, vec![weak.id]);
        assert_eq!(report.reused, vec![vec![first.id, second.id]]);
    }
}
