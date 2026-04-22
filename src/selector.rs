use crate::codexbar::CodexBarAccount;
use crate::usage::{usage_for_account, Usage, UsageMap};
use std::cmp::Ordering;

pub fn select_best_account(
    accounts: &[CodexBarAccount],
    usage_map: &UsageMap,
    now_ms: i64,
    min_token_ms: i64,
) -> Option<CodexBarAccount> {
    let mut candidates: Vec<CodexBarAccount> = accounts
        .iter()
        .filter(|account| account.expires_at > 0 && account.expires_at - now_ms > min_token_ms)
        .cloned()
        .map(|mut account| {
            account.usage = usage_for_account(usage_map, &account);
            account
        })
        .collect();

    candidates.sort_by(compare_candidates);
    candidates.into_iter().next()
}

pub fn compare_candidates(a: &CodexBarAccount, b: &CodexBarAccount) -> Ordering {
    metric(b.usage, |usage| usage.remaining5h)
        .partial_cmp(&metric(a.usage, |usage| usage.remaining5h))
        .unwrap_or(Ordering::Equal)
        .then_with(|| {
            metric(b.usage, |usage| usage.remaining7d)
                .partial_cmp(&metric(a.usage, |usage| usage.remaining7d))
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| b.updated_at.cmp(&a.updated_at))
        .then_with(|| stable_key(a).cmp(&stable_key(b)))
}

fn metric(usage: Option<Usage>, getter: fn(Usage) -> Option<f64>) -> f64 {
    usage.and_then(getter).unwrap_or(-1.0)
}

fn stable_key(account: &CodexBarAccount) -> String {
    account
        .email
        .as_ref()
        .or(account.account_id.as_ref())
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::Usage;
    use std::collections::HashMap;
    use std::path::PathBuf;

    const NOW: i64 = 1_776_816_000_000;

    #[test]
    fn selects_highest_5h_remaining_usage() {
        let mut usage = HashMap::new();
        usage.insert(
            "a@example.test".to_string(),
            Usage {
                remaining5h: Some(20.0),
                remaining7d: Some(100.0),
            },
        );
        usage.insert(
            "b@example.test".to_string(),
            Usage {
                remaining5h: Some(90.0),
                remaining7d: Some(50.0),
            },
        );

        let selected = select_best_account(
            &[
                account("a@example.test", "a", NOW + 60_000_000, 10),
                account("b@example.test", "b", NOW + 60_000_000, 1),
            ],
            &usage,
            NOW,
            15 * 60 * 1000,
        )
        .unwrap();

        assert_eq!(selected.email.as_deref(), Some("b@example.test"));
    }

    #[test]
    fn skips_tokens_expiring_too_soon() {
        let selected = select_best_account(
            &[
                account("soon@example.test", "soon", NOW + 30_000, 100),
                account("later@example.test", "later", NOW + 60_000_000, 1),
            ],
            &HashMap::new(),
            NOW,
            15 * 60 * 1000,
        )
        .unwrap();

        assert_eq!(selected.email.as_deref(), Some("later@example.test"));
    }

    #[test]
    fn falls_back_to_freshest_valid_account_without_usage() {
        let selected = select_best_account(
            &[
                account("old@example.test", "old", NOW + 60_000_000, 1),
                account("fresh@example.test", "fresh", NOW + 60_000_000, 2),
            ],
            &HashMap::new(),
            NOW,
            15 * 60 * 1000,
        )
        .unwrap();

        assert_eq!(selected.email.as_deref(), Some("fresh@example.test"));
    }

    fn account(email: &str, account_id: &str, expires_at: i64, updated_at: i64) -> CodexBarAccount {
        CodexBarAccount {
            email: Some(email.to_string()),
            id: None,
            account_id: Some(account_id.to_string()),
            auth_path: PathBuf::from(format!("/tmp/{account_id}/auth.json")),
            managed_home_path: PathBuf::from(format!("/tmp/{account_id}")),
            expires_at,
            expired: false,
            updated_at,
            workspace_label: None,
            usage: None,
        }
    }
}
