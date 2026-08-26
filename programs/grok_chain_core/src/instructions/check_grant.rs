use anchor_lang::prelude::*;

use crate::constants::{SEED_GRANT, SEED_GROK_ACCOUNT};
use crate::errors::GrokChainError;
use crate::events::GrantConsumed;
use crate::state::{CheckGrantArgs, Grant, GrokAccount};

pub fn handler(ctx: Context<CheckGrant>, args: CheckGrantArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let grant = &mut ctx.accounts.grant;
    let target = ctx.accounts.target_program.key();

    require!(!grant.revoked, GrokChainError::GrantRevoked);
    require!(now < grant.expires_at_unix, GrokChainError::GrantExpired);
    require!(
        grant.agent == ctx.accounts.agent.key(),
        GrokChainError::AgentMismatch
    );
    require!(
        ctx.accounts.target_program.executable,
        GrokChainError::TargetNotExecutable
    );
    require!(
        grant.allowed_programs.iter().any(|p| *p == target),
        GrokChainError::GrantProgramDenied
    );

    let spent = grant
        .spent_lamports
        .checked_add(args.amount_lamports)
        .ok_or(error!(GrokChainError::SpendOverflow))?;
    require!(
        spent <= grant.spend_cap_lamports,
        GrokChainError::GrantCapExceeded
    );
    grant.spent_lamports = spent;

    emit!(GrantConsumed {
        grant: grant.key(),
        grok_account: ctx.accounts.grok_account.key(),
        agent: grant.agent,
        amount_lamports: args.amount_lamports,
        spent_lamports: spent,
        spend_cap_lamports: grant.spend_cap_lamports,
        target_program: target,
        generation: grant.generation,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct CheckGrant<'info> {
    #[account(
        seeds = [SEED_GROK_ACCOUNT, grok_account.root.as_ref()],
        bump = grok_account.bump,
    )]
    pub grok_account: Account<'info, GrokAccount>,
    #[account(
        mut,
        seeds = [SEED_GRANT, grok_account.key().as_ref(), agent.key().as_ref()],
        bump = grant.bump,
        constraint = grant.grok_account == grok_account.key() @ GrokChainError::RootMismatch,
        constraint = grant.root == grok_account.root @ GrokChainError::RootMismatch,
        constraint = grant.agent == agent.key() @ GrokChainError::AgentMismatch,
    )]
    pub grant: Account<'info, Grant>,
    pub agent: Signer<'info>,
    /// CHECK: must be executable and on the grant allowlist (checked in handler, SPEC.md §6.5)
    pub target_program: UncheckedAccount<'info>,
}
