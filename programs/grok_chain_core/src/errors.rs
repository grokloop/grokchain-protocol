use anchor_lang::prelude::*;

/// SPEC.md §8. Discriminants 0..=15 are stable. Next free code: 17.
#[error_code]
pub enum GrokChainError {
    #[msg("root signer does not match GrokAccount.root")]
    UnauthorizedRoot = 0,
    #[msg("an active grant already exists for this agent")]
    GrantAlreadyActive = 1,
    #[msg("grant is revoked")]
    GrantRevoked = 2,
    #[msg("grant is expired")]
    GrantExpired = 3,
    #[msg("amount would exceed spend_cap_lamports")]
    GrantCapExceeded = 4,
    #[msg("target program is not on the allowlist")]
    GrantProgramDenied = 5,
    #[msg("signer is not the grant agent")]
    AgentMismatch = 6,
    #[msg("expires_at_unix must be non-zero")]
    ExpiryRequired = 7,
    #[msg("expires_at_unix must be strictly in the future")]
    ExpiryNotInFuture = 8,
    #[msg("allowed_programs longer than MAX_ALLOWED_PROGRAMS")]
    AllowlistTooLong = 9,
    #[msg("allowed_programs contains a duplicate")]
    AllowlistDuplicate = 10,
    #[msg("spend_cap_lamports is below spent_lamports")]
    CapBelowSpent = 11,
    #[msg("spent_lamports overflow")]
    SpendOverflow = 12,
    #[msg("target_program is not executable")]
    TargetNotExecutable = 13,
    #[msg("grant.grok_account or grant.root mismatch")]
    RootMismatch = 14,
    #[msg("grant_count overflow")]
    GrantCountOverflow = 15,
    #[msg("GrokAccount PDA is already initialized")]
    GrokAccountAlreadyExists = 16,
}
