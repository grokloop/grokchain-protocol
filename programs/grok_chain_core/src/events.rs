use anchor_lang::prelude::*;

/// SPEC.md §7. Never emit key material, seeds, or keypair paths.

#[event]
pub struct AccountCreated {
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub created_at_unix: i64,
}

#[event]
pub struct GrantIssued {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub agent: Pubkey,
    pub spend_cap_lamports: u64,
    pub expires_at_unix: i64,
    pub sponsor_eligible: bool,
    pub generation: u32,
    pub allowed_programs: Vec<Pubkey>,
    pub label: [u8; 32],
}

#[event]
pub struct GrantRevised {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub agent: Pubkey,
    pub spend_cap_lamports: u64,
    pub spent_lamports: u64,
    pub expires_at_unix: i64,
    pub sponsor_eligible: bool,
    pub generation: u32,
    pub allowed_programs: Vec<Pubkey>,
    pub label: [u8; 32],
}

#[event]
pub struct GrantRevoked {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub agent: Pubkey,
    pub generation: u32,
    pub spent_lamports: u64,
}

#[event]
pub struct GrantConsumed {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub agent: Pubkey,
    pub amount_lamports: u64,
    pub spent_lamports: u64,
    pub spend_cap_lamports: u64,
    pub target_program: Pubkey,
    pub generation: u32,
}
