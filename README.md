# grok-chain-core

Spec tree and local Anchor crate for **Grok Chain** identity/policy on Solana L1.

This folder is owned by **CORE**. It is the protocol spec and the v1 program that stores Grok Accounts and capability grants. It is not the website (`grokchain-web`), not brand, and not lore.

| Path | What it is |
| --- | --- |
| `SPEC.md` | Implementable v1 spec (source of truth) |
| `programs/grok_chain_core` | Anchor/Rust crate implementing SPEC.md |
| `tests/grok_chain_core.ts` | Anchor tests for SPEC.md §16 / §17 |
| `idl/grok_chain_core.json` | IDL copy. Not a live deployment. |
| `target/deploy/grok_chain_core-keypair.json` | Local program keypair |
| `target/deploy/grok_chain_core.so` | SBF artifact from `cargo-build-sbf` |

## Program id (local-only)

`declare_id!` is the pubkey of `target/deploy/grok_chain_core-keypair.json`:

`8WDhHSfrz6hMkmX7WteAAmyuWFLryHM2Kfc1r4k8EFXE`

**Local-only. Not deployed. Not devnet. Not mainnet.** Do not paste it into clients as if it were live.

Pinned in `Anchor.toml` / `Cargo.toml`: Anchor 0.30.1 (sha256 `global:` / `account:` / `event:` discriminators per SPEC.md).

## Build status (this box)

- `cargo test -p grok_chain_core --lib`: 6/6 spec-lock tests passed (spaces, seeds, error 0..=15, discriminator hashes, policy vectors).
- `cargo-build-sbf --tools-version v1.52` compiled `target/deploy/grok_chain_core.so`. The CLI then tried a Criterion dump and failed (no `bzip2`); the `.so` is still there.
- `anchor` CLI is not installed. `anchor build` / `anchor test` were not run. No local validator, so the TS file was not executed. §17.8 clock-warp needs bankrun / program-test; do not sleep real time.

```
cargo test -p grok_chain_core --lib
cargo-build-sbf --tools-version v1.52 --manifest-path programs/grok_chain_core/Cargo.toml
```

`blake3 = "=1.5.5"` is pinned so older platform-tools cargo can parse the graph (1.8+ pulls edition2024 `cpufeatures`).

## What this crate is not

- Intents (`pay` / `swap` / `deploy` / `call`) — **PROGRAMS**
- Official MCP / Grok Build skill / sponsored-gas paymaster — **DEVEX** (this crate only stores `sponsor_eligible`)
- Session/sequencer / MagicBlock- or Sonic-style ephemeral SVM / L1 settle-back — later, not this program
- Coin, stake, validators

Read `SPEC.md` before changing Rust.
