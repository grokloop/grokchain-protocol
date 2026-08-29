# Solana devnet (live)

Not mainnet. These ids were deployed and confirmed on-chain. Do not paste a local-only id as if it were this cluster.

## CORE — `grok_chain_core`

- Program: `7UtafKBBWNHEXC9PaNXu8USdZqL6VEWupsL7rS6LeVDj`
- Deploy: `bY6KSPKygiAWUesCQbimbTVjqg2GgHUHGPaD2dd8RErSy5LuPT8f7aZ1L8Jv3NrRDEhQhkkTBsqJN3ZiBgaEs7r`
- Slot: 488520369 (Finalized)
- RPC: `https://api.devnet.solana.com`
- Explorer: https://explorer.solana.com/address/7UtafKBBWNHEXC9PaNXu8USdZqL6VEWupsL7rS6LeVDj?cluster=devnet

## PROGRAMS router — `grok_chain_intents` (grant allowlist)

v1 router mode: a grant's `allowed_programs` must include this id. `check_grant` `target_program` is the router, not an inner DEX.

- Program: `EYhYtqLViS4H3FNt1Q8nGRHGt9oD87uaNsV2WJMNiRkz`
- Deploy: `F4FtsBSmvosDi72gX1c4n7J4Z8xZUjBZAN7TGtcuZ7ftbDAJmb2mMRNpGSLJcbn8fnkm2Ajj5syvG5D9o9hTdbx`
- Upgrade: `4xEMq9SaP4KZzMKc4NhfqMwo5akVzniYzjQNfD5a1iELykXHoPhhjzzYjnt2vAdMg4pCDCLQBGXpvQB8LoHLyRHP` (slot 488521581, CPI pointed at live CORE)
- First slot: 488520656 (Finalized)
- Explorer: https://explorer.solana.com/address/EYhYtqLViS4H3FNt1Q8nGRHGt9oD87uaNsV2WJMNiRkz?cluster=devnet

Do **not** allowlist the old local router `AXprcURLhSqj35v9DJyBkTSPGSoZ9AfTRxYyguQJwnT2`. That keypair is not this cluster.

Allowlist is per grant (`issue_grant` / `revise_grant`). CORE does not hardcode the router. Human root signs the grant.
