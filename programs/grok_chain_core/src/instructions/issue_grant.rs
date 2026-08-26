use anchor_lang::prelude::*;
use anchor_lang::solana_program::{program::invoke_signed, system_instruction};

use crate::constants::{SEED_GRANT, SEED_GROK_ACCOUNT};
use crate::errors::GrokChainError;
use crate::events::GrantIssued;
use crate::instructions::validate_policy_args;
use crate::state::{Grant, GrantPolicyArgs, GrokAccount};

/// sha256("account:Grant")[0..8] — SPEC.md §5.1
const GRANT_DISCRIMINATOR: [u8; 8] = [161, 166, 11, 205, 204, 135, 205, 54];

pub fn handler(ctx: Context<IssueGrant>, args: GrantPolicyArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    validate_policy_args(&args, now)?;

    let grant_info = ctx.accounts.grant.to_account_info();
    let (is_init, old_generation, old_bump) = {
        let data = grant_info.try_borrow_data()?;
        if data.is_empty() || data.iter().all(|b| *b == 0) {
            (true, 0u32, 0u8)
        } else if data.len() >= 8 && data[..8] == GRANT_DISCRIMINATOR {
            let mut slice: &[u8] = &data;
            let old = Grant::try_deserialize(&mut slice)?;
            require!(old.revoked, GrokChainError::GrantAlreadyActive);
            (false, old.generation, old.bump)
        } else {
            return err!(anchor_lang::error::ErrorCode::AccountDiscriminatorMismatch);
        }
    };

    let generation = if is_init {
        1u32
    } else {
        old_generation
            .checked_add(1)
            .ok_or(ProgramError::ArithmeticOverflow)?
    };

    let bump = if is_init {
        ctx.bumps.grant
    } else {
        old_bump
    };

    if is_init {
        let space = Grant::SPACE;
        let lamports = Rent::get()?.minimum_balance(space);
        let grok_key = ctx.accounts.grok_account.key();
        let agent_key = ctx.accounts.agent.key();
        let seeds: &[&[u8]] = &[SEED_GRANT, grok_key.as_ref(), agent_key.as_ref(), &[bump]];
        invoke_signed(
            &system_instruction::create_account(
                ctx.accounts.root.key,
                ctx.accounts.grant.key,
                lamports,
                space as u64,
                ctx.program_id,
            ),
            &[
                ctx.accounts.root.to_account_info(),
                ctx.accounts.grant.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
            ],
            &[seeds],
        )?;
    }

    let grok_account = &mut ctx.accounts.grok_account;
    grok_account.grant_count = grok_account
        .grant_count
        .checked_add(1)
        .ok_or(error!(GrokChainError::GrantCountOverflow))?;

    let grant_state = Grant {
        grok_account: grok_account.key(),
        root: grok_account.root,
        agent: ctx.accounts.agent.key(),
        spend_cap_lamports: args.spend_cap_lamports,
        spent_lamports: 0,
        allowed_programs: args.allowed_programs.clone(),
        expires_at_unix: args.expires_at_unix,
        revoked: false,
        sponsor_eligible: args.sponsor_eligible,
        bump,
        generation,
        issued_at_unix: now,
        label: args.label,
    };

    {
        let mut data = ctx.accounts.grant.try_borrow_mut_data()?;
        data.fill(0);
        let mut dst: &mut [u8] = &mut data;
        grant_state.try_serialize(&mut dst)?;
    }

    emit!(GrantIssued {
        grant: ctx.accounts.grant.key(),
        grok_account: grok_account.key(),
        root: grok_account.root,
        agent: ctx.accounts.agent.key(),
        spend_cap_lamports: args.spend_cap_lamports,
        expires_at_unix: args.expires_at_unix,
        sponsor_eligible: args.sponsor_eligible,
        generation,
        allowed_programs: args.allowed_programs,
        label: args.label,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct IssueGrant<'info> {
    #[account(mut)]
    pub root: Signer<'info>,
    #[account(
        mut,
        seeds = [SEED_GROK_ACCOUNT, grok_account.root.as_ref()],
        bump = grok_account.bump,
        constraint = grok_account.root == root.key() @ GrokChainError::UnauthorizedRoot,
    )]
    pub grok_account: Account<'info, GrokAccount>,
    /// CHECK: public agent identity being authorized; not a signer (SPEC.md §6.2)
    pub agent: UncheckedAccount<'info>,
    /// CHECK: PDA created or re-issued in the handler (SPEC.md §6.2). Not init_if_needed.
    #[account(
        mut,
        seeds = [SEED_GRANT, grok_account.key().as_ref(), agent.key().as_ref()],
        bump,
    )]
    pub grant: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}
