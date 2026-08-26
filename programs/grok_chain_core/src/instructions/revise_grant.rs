use anchor_lang::prelude::*;

use crate::constants::{SEED_GRANT, SEED_GROK_ACCOUNT};
use crate::errors::GrokChainError;
use crate::events::GrantRevised;
use crate::instructions::validate_policy_args;
use crate::state::{Grant, GrantPolicyArgs, GrokAccount};

pub fn handler(ctx: Context<ReviseGrant>, args: GrantPolicyArgs) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let grant = &mut ctx.accounts.grant;

    require!(!grant.revoked, GrokChainError::GrantRevoked);
    require!(grant.expires_at_unix > now, GrokChainError::GrantExpired);

    validate_policy_args(&args, now)?;

    require!(
        args.spend_cap_lamports >= grant.spent_lamports,
        GrokChainError::CapBelowSpent
    );

    grant.spend_cap_lamports = args.spend_cap_lamports;
    grant.allowed_programs = args.allowed_programs.clone();
    grant.expires_at_unix = args.expires_at_unix;
    grant.sponsor_eligible = args.sponsor_eligible;
    grant.label = args.label;

    emit!(GrantRevised {
        grant: grant.key(),
        grok_account: ctx.accounts.grok_account.key(),
        root: grant.root,
        agent: grant.agent,
        spend_cap_lamports: grant.spend_cap_lamports,
        spent_lamports: grant.spent_lamports,
        expires_at_unix: grant.expires_at_unix,
        sponsor_eligible: grant.sponsor_eligible,
        generation: grant.generation,
        allowed_programs: args.allowed_programs,
        label: args.label,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct ReviseGrant<'info> {
    pub root: Signer<'info>,
    #[account(
        seeds = [SEED_GROK_ACCOUNT, grok_account.root.as_ref()],
        bump = grok_account.bump,
        constraint = grok_account.root == root.key() @ GrokChainError::UnauthorizedRoot,
    )]
    pub grok_account: Account<'info, GrokAccount>,
    #[account(
        mut,
        seeds = [SEED_GRANT, grok_account.key().as_ref(), grant.agent.as_ref()],
        bump = grant.bump,
        constraint = grant.grok_account == grok_account.key() @ GrokChainError::RootMismatch,
        constraint = grant.root == grok_account.root @ GrokChainError::RootMismatch,
        constraint = grant.root == root.key() @ GrokChainError::UnauthorizedRoot,
    )]
    pub grant: Account<'info, Grant>,
}
