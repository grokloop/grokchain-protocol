## Tests (localnet only)

Unit: cargo test -p grok_chain_core --lib  (6 passed)
On-chain: anchor test --skip-build  (20 passed, local validator + mocha)
Rebuild: cargo-build-sbf --tools-version v1.52 --manifest-path programs/grok_chain_core/Cargo.toml
Bare anchor test (with build) fails: platform-tools cargo 1.75 cannot parse edition2024 crates.
Clock-warp is skipped in tests/grok_chain_core.ts (no bankrun). Do not deploy to devnet.

PATH needs ~/.avm/bin ~/.cargo/bin and solana active_release/bin. Wallet: ~/.config/solana/id.json
