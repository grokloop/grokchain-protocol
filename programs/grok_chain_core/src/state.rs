use anchor_lang::prelude::*;

use crate::constants::MAX_ALLOWED_PROGRAMS;

/// SPEC.md §5.2. Field order is the Borsh order. Space = 53.
#[account]
pub struct GrokAccount {
    pub root: Pubkey,
    pub bump: u8,
    pub created_at_unix: i64,
    pub grant_count: u32,
}

impl GrokAccount {
    pub const SPACE: usize = 8 + 32 + 1 + 8 + 4; // 53
}

/// SPEC.md §5.3. Field order is the Borsh order. Allocated space = 435.
#[account]
pub struct Grant {
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub agent: Pubkey,
    pub spend_cap_lamports: u64,
    pub spent_lamports: u64,
    pub allowed_programs: Vec<Pubkey>,
    pub expires_at_unix: i64,
    pub revoked: bool,
    pub sponsor_eligible: bool,
    pub bump: u8,
    pub generation: u32,
    pub issued_at_unix: i64,
    pub label: [u8; 32],
}

impl Grant {
    pub const SPACE: usize = 8
        + 32
        + 32
        + 32
        + 8
        + 8
        + 4
        + 32 * MAX_ALLOWED_PROGRAMS
        + 8
        + 1
        + 1
        + 1
        + 4
        + 8
        + 32; // 435
}

/// SPEC.md §5.4. Shared by issue_grant and revise_grant.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct GrantPolicyArgs {
    pub spend_cap_lamports: u64,
    pub allowed_programs: Vec<Pubkey>,
    pub expires_at_unix: i64,
    pub sponsor_eligible: bool,
    pub label: [u8; 32],
}

/// SPEC.md §5.4. check_grant args. Wire: 8-byte disc + Borsh u64.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct CheckGrantArgs {
    pub amount_lamports: u64,
}
