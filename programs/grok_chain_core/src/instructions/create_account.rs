use anchor_lang::prelude::*;

use crate::constants::SEED_GROK_ACCOUNT;
use crate::events::AccountCreated;
use crate::instructions::create_pda_even_if_prefunded;
use crate::state::GrokAccount;

/// sha256("account:GrokAccount")[0..8] — SPEC.md §5.1
const GROK_ACCOUNT_DISCRIMINATOR: [u8; 8] = [59, 163, 255, 43, 255, 145, 237, 105];

pub fn handler(ctx: Context<CreateAccount>) -> Result<()> {
    let info = ctx.accounts.grok_account.to_account_info();
    {
        let data = info.try_borrow_data()?;
        if data.is_empty() || data.iter().all(|b| *b == 0) {
            // first init — System-owned empty (possibly pre-funded).
        } else if data.len() >= 8 && data[..8] == GROK_ACCOUNT_DISCRIMINATOR {
            return err!(crate::errors::GrokChainError::GrokAccountAlreadyExists);
        } else {
            return err!(anchor_lang::error::ErrorCode::AccountDiscriminatorMismatch);
        }
    }

    let space = GrokAccount::SPACE;
    let bump = ctx.bumps.grok_account;
    let root_key = ctx.accounts.root.key();
    let seeds: &[&[u8]] = &[SEED_GROK_ACCOUNT, root_key.as_ref(), &[bump]];
    create_pda_even_if_prefunded(
        &ctx.accounts.root.to_account_info(),
        &ctx.accounts.grok_account.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        ctx.program_id,
        space,
        seeds,
    )?;

    let now = Clock::get()?.unix_timestamp;
    let state = GrokAccount {
        root: root_key,
        bump,
        created_at_unix: now,
        grant_count: 0,
    };
    {
        let mut data = ctx.accounts.grok_account.try_borrow_mut_data()?;
        data.fill(0);
        let mut dst: &mut [u8] = &mut data;
        state.try_serialize(&mut dst)?;
    }

    emit!(AccountCreated {
        grok_account: ctx.accounts.grok_account.key(),
        root: root_key,
        created_at_unix: now,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct CreateAccount<'info> {
    #[account(mut)]
    pub root: Signer<'info>,
    /// CHECK: PDA created in the handler. Grief-proof vs a pre-funded System account.
    /// Existing initialized GrokAccounts still fail (discriminator present).
    #[account(
        mut,
        seeds = [SEED_GROK_ACCOUNT, root.key().as_ref()],
        bump
    )]
    pub grok_account: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}
