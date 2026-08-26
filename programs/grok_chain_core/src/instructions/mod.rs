// pub use * is required: Anchor 0.30 #[program] resolves __client_accounts_* via crate-root globs.
pub mod check_grant;
pub mod create_account;
pub mod issue_grant;
pub mod revise_grant;
pub mod revoke_grant;

pub use check_grant::*;
pub use create_account::*;
pub use issue_grant::*;
pub use revise_grant::*;
pub use revoke_grant::*;

use anchor_lang::prelude::*;

use crate::constants::MAX_ALLOWED_PROGRAMS;
use crate::errors::GrokChainError;
use crate::state::GrantPolicyArgs;

/// Shared issue/revise policy checks. Order matches SPEC.md §6.2 / §6.3.
pub fn validate_policy_args(args: &GrantPolicyArgs, now: i64) -> Result<()> {
    require!(
        args.allowed_programs.len() <= MAX_ALLOWED_PROGRAMS,
        GrokChainError::AllowlistTooLong
    );
    require!(args.expires_at_unix != 0, GrokChainError::ExpiryRequired);
    require!(
        args.expires_at_unix > now,
        GrokChainError::ExpiryNotInFuture
    );
    for i in 0..args.allowed_programs.len() {
        for j in 0..i {
            require!(
                args.allowed_programs[i] != args.allowed_programs[j],
                GrokChainError::AllowlistDuplicate
            );
        }
    }
    Ok(())
}
