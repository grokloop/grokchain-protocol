//! Grok Chain core identity/policy program (v1).
//! Implements SPEC.md. Not a VM, sequencer, intent router, or coin.
//!
//! `declare_id!` is the pubkey of target/deploy/grok_chain_core-keypair.json.

use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

pub use constants::*;
pub use errors::*;
pub use events::*;
pub use instructions::*;
pub use state::*;

// local keypair, will be the program id once deployed to devnet; not mainnet; not live until a signature exists.
declare_id!("7UtafKBBWNHEXC9PaNXu8USdZqL6VEWupsL7rS6LeVDj");

#[program]
pub mod grok_chain_core {
    use super::*;

    pub fn create_account(ctx: Context<CreateAccount>) -> Result<()> {
        instructions::create_account::handler(ctx)
    }

    pub fn issue_grant(ctx: Context<IssueGrant>, args: GrantPolicyArgs) -> Result<()> {
        instructions::issue_grant::handler(ctx, args)
    }

    pub fn revise_grant(ctx: Context<ReviseGrant>, args: GrantPolicyArgs) -> Result<()> {
        instructions::revise_grant::handler(ctx, args)
    }

    pub fn revoke_grant(ctx: Context<RevokeGrant>) -> Result<()> {
        instructions::revoke_grant::handler(ctx)
    }

    pub fn check_grant(ctx: Context<CheckGrant>, args: CheckGrantArgs) -> Result<()> {
        instructions::check_grant::handler(ctx, args)
    }
}

pub fn grok_account_pda(program_id: &Pubkey, root: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_GROK_ACCOUNT, root.as_ref()], program_id)
}

pub fn grant_pda(program_id: &Pubkey, grok_account: &Pubkey, agent: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[SEED_GRANT, grok_account.as_ref(), agent.as_ref()], program_id)
}

#[cfg(test)]
mod spec_lock {
    use super::*;
    use anchor_lang::solana_program::hash::hash;

    fn disc(prefix: &str, name: &str) -> [u8; 8] {
        let d = hash(format!("{prefix}:{name}").as_bytes());
        let mut out = [0u8; 8];
        out.copy_from_slice(&d.to_bytes()[..8]);
        out
    }

    #[test]
    fn spaces_match_spec() {
        assert_eq!(GrokAccount::SPACE, 53);
        assert_eq!(Grant::SPACE, 435);
    }

    #[test]
    fn seeds_match_spec() {
        assert_eq!(SEED_GROK_ACCOUNT, b"grok-account");
        assert_eq!(SEED_GRANT, b"grant");
        assert_eq!(SEED_GROK_ACCOUNT, &[103, 114, 111, 107, 45, 97, 99, 99, 111, 117, 110, 116]);
        assert_eq!(SEED_GRANT, &[103, 114, 97, 110, 116]);
        assert_eq!(MAX_ALLOWED_PROGRAMS, 8);
        assert_eq!(LABEL_LEN, 32);
    }

    #[test]
    fn error_discriminants_0_to_16() {
        assert_eq!(GrokChainError::UnauthorizedRoot as u32, 0);
        assert_eq!(GrokChainError::GrantAlreadyActive as u32, 1);
        assert_eq!(GrokChainError::GrantRevoked as u32, 2);
        assert_eq!(GrokChainError::GrantExpired as u32, 3);
        assert_eq!(GrokChainError::GrantCapExceeded as u32, 4);
        assert_eq!(GrokChainError::GrantProgramDenied as u32, 5);
        assert_eq!(GrokChainError::AgentMismatch as u32, 6);
        assert_eq!(GrokChainError::ExpiryRequired as u32, 7);
        assert_eq!(GrokChainError::ExpiryNotInFuture as u32, 8);
        assert_eq!(GrokChainError::AllowlistTooLong as u32, 9);
        assert_eq!(GrokChainError::AllowlistDuplicate as u32, 10);
        assert_eq!(GrokChainError::CapBelowSpent as u32, 11);
        assert_eq!(GrokChainError::SpendOverflow as u32, 12);
        assert_eq!(GrokChainError::TargetNotExecutable as u32, 13);
        assert_eq!(GrokChainError::RootMismatch as u32, 14);
        assert_eq!(GrokChainError::GrantCountOverflow as u32, 15);
        assert_eq!(GrokChainError::GrokAccountAlreadyExists as u32, 16);
    }

    #[test]
    fn account_instruction_event_discriminators() {
        assert_eq!(disc("account", "GrokAccount"), [59, 163, 255, 43, 255, 145, 237, 105]);
        assert_eq!(disc("account", "Grant"), [161, 166, 11, 205, 204, 135, 205, 54]);
        assert_eq!(disc("global", "create_account"), [99, 20, 130, 119, 196, 235, 131, 149]);
        assert_eq!(disc("global", "issue_grant"), [65, 190, 99, 75, 71, 70, 20, 107]);
        assert_eq!(disc("global", "revise_grant"), [5, 225, 71, 127, 205, 246, 234, 59]);
        assert_eq!(disc("global", "revoke_grant"), [134, 180, 57, 39, 152, 7, 154, 98]);
        assert_eq!(disc("global", "check_grant"), [223, 172, 131, 140, 15, 133, 209, 250]);
        assert_eq!(disc("event", "AccountCreated"), [70, 39, 6, 173, 118, 198, 190, 91]);
        assert_eq!(disc("event", "GrantIssued"), [119, 88, 64, 175, 62, 153, 137, 125]);
        assert_eq!(disc("event", "GrantRevised"), [128, 229, 232, 241, 206, 253, 5, 116]);
        assert_eq!(disc("event", "GrantRevoked"), [192, 60, 253, 12, 110, 158, 200, 30]);
        assert_eq!(disc("event", "GrantConsumed"), [98, 0, 80, 82, 111, 10, 81, 246]);
    }

    #[test]
    fn policy_vectors_without_runtime() {
        let p = Pubkey::new_from_array([1u8; 32]);
        let now = 1_700_000_000i64;

        let zero_exp = GrantPolicyArgs {
            spend_cap_lamports: 0,
            allowed_programs: vec![],
            expires_at_unix: 0,
            sponsor_eligible: false,
            label: [0u8; 32],
        };
        assert!(validate_policy_args(&zero_exp, now).is_err());

        let eq_now = GrantPolicyArgs {
            expires_at_unix: now,
            ..zero_exp.clone()
        };
        assert!(validate_policy_args(&eq_now, now).is_err());

        let too_long = GrantPolicyArgs {
            allowed_programs: vec![p; 9],
            expires_at_unix: now + 60,
            ..zero_exp.clone()
        };
        assert!(validate_policy_args(&too_long, now).is_err());

        let dup = GrantPolicyArgs {
            allowed_programs: vec![p, p],
            expires_at_unix: now + 60,
            ..zero_exp.clone()
        };
        assert!(validate_policy_args(&dup, now).is_err());

        let ok = GrantPolicyArgs {
            allowed_programs: vec![p],
            expires_at_unix: now + 60,
            spend_cap_lamports: 1000,
            sponsor_eligible: true,
            label: [0u8; 32],
        };
        assert!(validate_policy_args(&ok, now).is_ok());
    }
}
