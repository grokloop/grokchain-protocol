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

use anchor_lang::solana_program::{
    program::{invoke, invoke_signed},
    system_instruction,
};

/// Create a program-owned PDA even when a griefer pre-funded it.
///
/// Bare `create_account` fails if the destination already holds lamports, so
/// anyone could permanently block a PDA by sending it 1 lamport first. When
/// the account is empty (System-owned, no data) we fall back to transfer +
/// allocate + assign. Nobody but this program can sign for the PDA, so an
/// attacker can only move lamports in — not allocate, assign, or write it.
pub fn create_pda_even_if_prefunded<'info>(
    payer: &AccountInfo<'info>,
    pda: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    program_id: &Pubkey,
    space: usize,
    seeds: &[&[u8]],
) -> Result<()> {
    let required = Rent::get()?.minimum_balance(space);
    let current = pda.lamports();

    if current == 0 {
        invoke_signed(
            &system_instruction::create_account(
                payer.key,
                pda.key,
                required,
                space as u64,
                program_id,
            ),
            &[payer.clone(), pda.clone(), system_program.clone()],
            &[seeds],
        )?;
        return Ok(());
    }

    if required > current {
        invoke(
            &system_instruction::transfer(payer.key, pda.key, required - current),
            &[payer.clone(), pda.clone(), system_program.clone()],
        )?;
    }
    invoke_signed(
        &system_instruction::allocate(pda.key, space as u64),
        &[pda.clone(), system_program.clone()],
        &[seeds],
    )?;
    invoke_signed(
        &system_instruction::assign(pda.key, program_id),
        &[pda.clone(), system_program.clone()],
        &[seeds],
    )?;
    Ok(())
}
