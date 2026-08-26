use anchor_lang::prelude::*;

use crate::constants::{SEED_GRANT, SEED_GROK_ACCOUNT};
use crate::errors::GrokChainError;
use crate::events::GrantRevoked;
use crate::state::{Grant, GrokAccount};

pub fn handler(ctx: Context<RevokeGrant>) -> Result<()> {
    let grant = &mut ctx.accounts.grant;
    require!(!grant.revoked, GrokChainError::GrantRevoked);
    grant.revoked = true;

    emit!(GrantRevoked {
        grant: grant.key(),
        grok_account: ctx.accounts.grok_account.key(),
        root: grant.root,
        agent: grant.agent,
        generation: grant.generation,
        spent_lamports: grant.spent_lamports,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct RevokeGrant<'info> {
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
