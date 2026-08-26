use anchor_lang::prelude::*;

use crate::constants::SEED_GROK_ACCOUNT;
use crate::events::AccountCreated;
use crate::state::GrokAccount;

pub fn handler(ctx: Context<CreateAccount>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let grok_account = &mut ctx.accounts.grok_account;
    grok_account.root = ctx.accounts.root.key();
    grok_account.bump = ctx.bumps.grok_account;
    grok_account.created_at_unix = now;
    grok_account.grant_count = 0;

    emit!(AccountCreated {
        grok_account: grok_account.key(),
        root: grok_account.root,
        created_at_unix: now,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct CreateAccount<'info> {
    #[account(mut)]
    pub root: Signer<'info>,
    #[account(
        init,
        payer = root,
        space = GrokAccount::SPACE,
        seeds = [SEED_GROK_ACCOUNT, root.key().as_ref()],
        bump
    )]
    pub grok_account: Account<'info, GrokAccount>,
    pub system_program: Program<'info, System>,
}
