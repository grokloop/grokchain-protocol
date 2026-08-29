# Grok Chain Core — Identity / Policy Program (v1)

Status: **spec, not deployed.** This is the implementable contract for an Anchor/Rust program that lives on **Solana L1** (localnet, then devnet). It is the policy root. It is not a VM, not a sequencer, and not a coin.

Crate name (v1): `grok_chain_core`  
Program module: `grok_chain_core`  
IDL name: `grok_chain_core`

```rust
// TODO(CORE): replace with the pubkey of target/deploy/grok_chain_core-keypair.json
// after `anchor keys sync`. This string is a documented placeholder.
// It is NOT a deployed program. It is NOT devnet. It is NOT mainnet.
// Do not paste it into clients as if it were live.
declare_id!("GrokCore11111111111111111111111111111111111");
```

If `declare_id!` rejects the placeholder, that is expected. Generate a keypair, sync, and put the real pubkey only in source — never treat any id in this document as shipped.
The crate `declare_id!` is the local keypair pubkey, not a cluster claim.

Anchor instruction/account/event discriminators below assume **Anchor 0.30+** (`sha256("global:<ix>")[0..8]`, `sha256("account:<Name>")[0..8]`, `sha256("event:<Name>")[0..8]`). If the workspace is on a newer Anchor that changes this, recompute and update the tables; do not silently drift.

---

## 1. Scope and non-goals

**This program does**

- Create one `GrokAccount` PDA per human root pubkey.
- Issue, revise, revoke, and check capability `Grant` PDAs.
- Enforce spend cap (SOL lamports), program allowlist, expiry, and revoked flag.
- Increment `spent_lamports` on a successful `check_grant`.
- Emit events so SURFACE can index.

**This program does not**

- Hold or emit seed phrases, private keys, or wallet backups. None exist in this design.
- Invent a VM. Later session/sequencer rides MagicBlock- or Sonic North Star-style ephemeral SVM. Not this crate.
- Sequence sessions or settle session state back to L1. Those consult this program; they are not this program.
- Implement intents (`pay`, `swap`, `deploy`, `call`). PROGRAMS owns those.
- Implement official MCP. DEVEX / PROGRAMS own that.
- Implement a paymaster / sponsored gas. Grant may flag `sponsor_eligible`. That is a hook only.
- Coin, staking, validators, node operator policy (year-two, legal first).
- SPL / token spend caps (v1 is SOL lamports only).
- Root rotation / account transfer.
- Multi-grant-per-agent, session-authority delegates, or pause-all.

One screen: human wallet is root. Agent is a pubkey the grant authorizes. Agent never holds the human's keys. Agent signs `check_grant` in v1.

---

## 2. Account model

| Object | Type | Who signs create | Identity |
| --- | --- | --- | --- |
| Human root | Solana pubkey (wallet) | n/a — it *is* the signer | Root of one `GrokAccount` |
| `GrokAccount` | PDA | Root | One per root |
| Agent | Solana pubkey (keypair the agent process holds) | Does **not** sign issue | Public identity, not a secret |
| `Grant` | PDA | Root | One live grant per `(GrokAccount, agent)` |

**Human root.** A Solana pubkey. Signs `create_account`, `issue_grant`, `revise_grant`, `revoke_grant`. Never handed to the agent. Not stored as a seed. Not logged as key material.

**Agent identity.** A Solana pubkey. The grant authorizes that pubkey to pass `check_grant`. The agent signs session / intent txs later. The human never hands the agent a seed. How the agent process generates and stores its own keypair is outside this program (DEVEX). This program only stores the pubkey.

**v1 grant keying (locked): one grant PDA per `(GrokAccount, agent pubkey)`.**

Justification: v1 identity is one capability envelope per agent under a root. PROGRAMS can derive the grant from `(root → grok_account, agent)` with no nonce table. Concurrent second envelopes for the same agent are out of scope; use `revise_grant` or revoke + re-issue. A nonce-keyed grant (`[b"grant", account, nonce]`) is a later option if PRODUCT wants two live envelopes per agent.

Re-issue after revoke uses the **same PDA** (see `issue_grant`). `generation` increments so indexers can tell lives apart.

---

## 3. Constants (v1)

| Name | Value | Notes |
| --- | --- | --- |
| `SEED_GROK_ACCOUNT` | `b"grok-account"` | 12 bytes |
| `SEED_GRANT` | `b"grant"` | 5 bytes |
| `MAX_ALLOWED_PROGRAMS` | `8` | Hard max. Account is bounded. |
| `LABEL_LEN` | `32` | UTF-8, zero-padded. Not a secret. |
| `EXPIRY_REQUIRED` | yes | `expires_at_unix == 0` is rejected |
| `SPEND_ASSET` | SOL lamports (`u64`) | No SPL in v1 |
| `CHECK_SIGNER` | grant's `agent` | No session authority in v1 |

```rust
pub const SEED_GROK_ACCOUNT: &[u8] = b"grok-account";
pub const SEED_GRANT: &[u8] = b"grant";
pub const MAX_ALLOWED_PROGRAMS: usize = 8;
pub const LABEL_LEN: usize = 32;
```

---

## 4. PDA seed formulas

Write these as bytes. Do not hash them yourself; pass them to `Pubkey::find_program_address`.

### 4.1 `GrokAccount`

```text
seeds = [
  b"grok-account",          // [103, 114, 111, 107, 45, 97, 99, 99, 111, 117, 110, 116]
  root.as_ref(),            // 32 bytes, the human wallet pubkey
]
program_id = grok_chain_core
```

Hex of the literal seed: `67 72 6f 6b 2d 61 63 63 6f 75 6e 74`.

Bump is stored in `GrokAccount.bump`.

### 4.2 `Grant`

```text
seeds = [
  b"grant",                      // [103, 114, 97, 110, 116]
  grok_account.key().as_ref(),   // 32 bytes — the GrokAccount PDA address, not the root
  agent.as_ref(),                // 32 bytes — the agent identity pubkey
]
program_id = grok_chain_core
```

Hex of the literal seed: `67 72 61 6e 74`.

Derivation order: `root → GrokAccount PDA → Grant PDA`. Clients and PROGRAMS must not seed the grant with `root` directly.

Bump is stored in `Grant.bump`.

### 4.3 Client helpers

```rust
pub fn grok_account_pda(program_id: &Pubkey, root: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"grok-account", root.as_ref()], program_id)
}

pub fn grant_pda(program_id: &Pubkey, grok_account: &Pubkey, agent: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"grant", grok_account.as_ref(), agent.as_ref()], program_id)
}
```

---

## 5. Exact Borsh / Anchor layouts

Serialization: Borsh, little-endian, field order = struct order.  
Every `#[account]` type is prefixed by the 8-byte Anchor account discriminator.

Do not insert hidden alignment padding between fields. Optional trailing reserved bytes are specified only where listed.

### 5.1 Account discriminators

| Type | `sha256("account:<Name>")[0..8]` | bytes |
| --- | --- | --- |
| `GrokAccount` | `0x3ba3ff2bff91ed69` | `59, 163, 255, 43, 255, 145, 237, 105` |
| `Grant` | `0xa1a60bcdcc87cd36` | `161, 166, 11, 205, 204, 135, 205, 54` |

### 5.2 `GrokAccount`

```rust
#[account]
pub struct GrokAccount {
    pub root: Pubkey,            // 32  human wallet; immutable in v1
    pub bump: u8,                //  1  PDA bump
    pub created_at_unix: i64,    //  8  Clock unix ts at create
    pub grant_count: u32,        //  4  times issue_grant succeeded (incl. re-issue)
}
```

| Field | Type | Size | Notes |
| --- | --- | --- | --- |
| discriminator | `[u8; 8]` | 8 | see table |
| `root` | `Pubkey` | 32 | signer of create/issue/revise/revoke |
| `bump` | `u8` | 1 | |
| `created_at_unix` | `i64` | 8 | |
| `grant_count` | `u32` | 4 | monotonic; not decremented on revoke |

**Space:** `8 + 32 + 1 + 8 + 4 = 53`

```rust
impl GrokAccount {
    pub const SPACE: usize = 8 + 32 + 1 + 8 + 4; // 53
}
```

`init` uses `space = GrokAccount::SPACE`. No realloc in v1.

### 5.3 `Grant`

```rust
#[account]
pub struct Grant {
    pub grok_account: Pubkey,                 // 32
    pub root: Pubkey,                         // 32  denormalized; must match GrokAccount.root
    pub agent: Pubkey,                        // 32  authorized signer for check_grant
    pub spend_cap_lamports: u64,              //  8  0 = no SOL spend
    pub spent_lamports: u64,                  //  8  incremented by check_grant only
    pub allowed_programs: Vec<Pubkey>,        //  4 + 32*n, n ≤ 8
    pub expires_at_unix: i64,                 //  8  required; 0 rejected
    pub revoked: bool,                        //  1
    pub sponsor_eligible: bool,               //  1  hook only; unused by this program
    pub bump: u8,                             //  1
    pub generation: u32,                      //  4  1 on first issue; +1 on re-issue
    pub issued_at_unix: i64,                  //  8  last successful issue / re-issue
    pub label: [u8; 32],                      // 32  optional UTF-8, zero-padded
}
```

| Field | Type | Size | Notes |
| --- | --- | --- | --- |
| discriminator | `[u8; 8]` | 8 | see table |
| `grok_account` | `Pubkey` | 32 | parent PDA |
| `root` | `Pubkey` | 32 | copy of parent root |
| `agent` | `Pubkey` | 32 | public identity |
| `spend_cap_lamports` | `u64` | 8 | |
| `spent_lamports` | `u64` | 8 | |
| `allowed_programs` | `Vec<Pubkey>` | `4 + 32*n` | Borsh: `u32` len then pubkeys |
| `expires_at_unix` | `i64` | 8 | |
| `revoked` | `bool` | 1 | |
| `sponsor_eligible` | `bool` | 1 | |
| `bump` | `u8` | 1 | |
| `generation` | `u32` | 4 | |
| `issued_at_unix` | `i64` | 8 | |
| `label` | `[u8; 32]` | 32 | |

**Allocated space (always rent-exempt for 8 programs):**

```
8 + 32 + 32 + 32 + 8 + 8 + 4 + (32 * 8) + 8 + 1 + 1 + 1 + 4 + 8 + 32
= 435
```

```rust
impl Grant {
    pub const SPACE: usize = 8
        + 32 + 32 + 32
        + 8 + 8
        + 4 + 32 * MAX_ALLOWED_PROGRAMS
        + 8
        + 1 + 1 + 1
        + 4
        + 8
        + 32; // 435
}
```

Always `init` / keep `space = Grant::SPACE` even if the allowlist is shorter, so `revise_grant` can grow the vec to 8 without `realloc`.

On-chain Borsh length of a live grant with `n` programs is `435 - 32*(8-n)`. Rent is paid for 435.

### 5.4 Instruction discriminators and data

Discriminator is the first 8 bytes of the instruction data. Args follow, Borsh-encoded.

| Instruction | `sha256("global:<name>")[0..8]` | bytes |
| --- | --- | --- |
| `create_account` | `0x63148277c4eb8395` | `99, 20, 130, 119, 196, 235, 131, 149` |
| `issue_grant` | `0x41be634b4746146b` | `65, 190, 99, 75, 71, 70, 20, 107` |
| `revise_grant` | `0x05e1477fcdf6ea3b` | `5, 225, 71, 127, 205, 246, 234, 59` |
| `revoke_grant` | `0x86b4392798079a62` | `134, 180, 57, 39, 152, 7, 154, 98` |
| `check_grant` | `0xdfac838c0f85d1fa` | `223, 172, 131, 140, 15, 133, 209, 250` |

#### `create_account` args

None. Data = discriminator only (8 bytes).

#### `issue_grant` / `revise_grant` args

Same Borsh layout (full replace of mutable policy fields):

```rust
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct GrantPolicyArgs {
    pub spend_cap_lamports: u64,       // 8
    pub allowed_programs: Vec<Pubkey>, // 4 + 32*n, n ≤ 8
    pub expires_at_unix: i64,          // 8
    pub sponsor_eligible: bool,        // 1
    pub label: [u8; 32],               // 32
}
```

`issue_grant` data size: `8 + 8 + 4 + 32*n + 8 + 1 + 32`.  
`revise_grant` data size: same.

#### `revoke_grant` args

None. Data = discriminator only.

#### `check_grant` args

```rust
pub struct CheckGrantArgs {
    pub amount_lamports: u64, // 8
}
```

Data size: `8 + 8 = 16`.

`target_program` is an **account**, not an arg (see §6.5).

---

## 6. Instructions

Clock for every time check: `Clock::get()?.unix_timestamp`. Do not take a timestamp from the client.

Shared root constraint:

```text
root.key() == grok_account.root
root is Signer
```

### 6.1 `create_account`

Creates the `GrokAccount` PDA. One per root. Fails if already initialized.

**Accounts**

| Account | Mut | Signer | Type | Constraints |
| --- | --- | --- | --- | --- |
| `root` | yes (payer) | yes | `Signer` | pays rent |
| `grok_account` | yes | no | `Account<GrokAccount>` | `init`, seeds `[b"grok-account", root.key().as_ref()]`, `space = 53`, `payer = root` |
| `system_program` | no | no | `Program<System>` | |

**Args:** none.

**Handler**

1. `now = Clock::get()?.unix_timestamp`
2. Set `root = root.key()`, `bump = ctx.bumps.grok_account`, `created_at_unix = now`, `grant_count = 0`
3. Emit `AccountCreated`

**Fails:** PDA already in use (runtime / Anchor init). No custom body errors required.

### 6.2 `issue_grant`

Creates a new grant, or **re-issues** on the same PDA if the existing grant is `revoked == true`.

Agent does **not** sign. The human authorizes a pubkey that may be offline.

**Accounts**

| Account | Mut | Signer | Type | Constraints |
| --- | --- | --- | --- | --- |
| `root` | yes (payer on first init) | yes | `Signer` | `root.key() == grok_account.root` |
| `grok_account` | yes | no | `Account<GrokAccount>` | seeds `[b"grok-account", grok_account.root.as_ref()]`, bump |
| `agent` | no | no | `UncheckedAccount` | address is the identity being authorized; not a signer |
| `grant` | yes | no | see below | seeds `[b"grant", grok_account.key().as_ref(), agent.key().as_ref()]` |
| `system_program` | no | no | `Program<System>` | |

`grant` handling (do **not** use unconstrained `init_if_needed` without the rules below):

- If the account is **uninitialized** (no data / no `Grant` discriminator): `invoke_signed` `system_instruction::create_account` with `space = Grant::SPACE`, payer `root`, then write the struct. Store bump from `find_program_address`.
- If the account **is** a `Grant` and `revoked == false`: fail `GrantAlreadyActive`.
- If the account **is** a `Grant` and `revoked == true`: re-issue in place (no new alloc). `generation = old.generation.checked_add(1)`, `spent_lamports = 0`, apply new policy. Do not change `agent`, `grok_account`, `root`, or `bump`.

Anchor sketch: two account structs is acceptable (`IssueGrantInit` with `init`, `IssueGrantReissue` without) if the client picks the right one. On-chain rule is the same. Prefer one instruction name in the IDL: `issue_grant`.

**Args:** `GrantPolicyArgs`

**Checks (both init and re-issue)**

1. `allowed_programs.len() <= MAX_ALLOWED_PROGRAMS` else `AllowlistTooLong`
2. `expires_at_unix != 0` else `ExpiryRequired`
3. `expires_at_unix > Clock::get()?.unix_timestamp` else `ExpiryNotInFuture`
4. Duplicate pubkeys in the allowlist: **v1 rejects** (`AllowlistDuplicate`). Order is preserved as submitted.
5. `spend_cap_lamports` may be `0` (no SOL spend; program calls still ok if allowlisted).

**Write**

- `grok_account`, `root`, `agent`, `bump` as above
- `spend_cap_lamports`, `allowed_programs`, `expires_at_unix`, `sponsor_eligible`, `label` from args
- `spent_lamports = 0`
- `revoked = false`
- `generation = 1` on first init, else `old + 1`
- `issued_at_unix = now`
- `grok_account.grant_count = grok_account.grant_count.checked_add(1)` else `GrantCountOverflow`

**Emit:** `GrantIssued`

### 6.3 `revise_grant`

**Rule (locked):** only `root` may revise. Root may **tighten or expand**. The grant / agent **cannot** raise the cap or call this instruction. Anyone can *observe* expiry by reading the account; there is no observe instruction.

Expand examples: raise `spend_cap_lamports`, push `expires_at_unix` further into the future, add programs (still `≤ 8`), set `sponsor_eligible = true`.  
Tighten examples: lower cap (not below `spent_lamports`), shorten expiry (still must be `> now`), remove programs, clear `sponsor_eligible`.

Cannot change `agent` (different PDA). Cannot change `spent_lamports`. Cannot un-revoke (use `issue_grant`). Cannot revise a revoked grant (`GrantRevoked`).

**Accounts**

| Account | Mut | Signer | Type | Constraints |
| --- | --- | --- | --- | --- |
| `root` | no | yes | `Signer` | `== grok_account.root` and `== grant.root` |
| `grok_account` | no | no | `Account<GrokAccount>` | PDA seeds + bump |
| `grant` | yes | no | `Account<Grant>` | PDA seeds with `grant.agent`; `grant.grok_account == grok_account.key()` |

No `agent` account is required (taken from `grant.agent` for seeds).

**Args:** `GrantPolicyArgs` (full replace of policy fields; not a patch).

**Checks**

1. `grant.revoked == false` else `GrantRevoked`
2. `grant.expires_at_unix > now` — revising an already-expired grant is **rejected** (`GrantExpired`). Root must `revoke_grant` then `issue_grant`, or if they want a new life on the same PDA: revoke + re-issue. (v1 pick: no resurrection via revise.)
3. Same allowlist / expiry rules as issue (`AllowlistTooLong`, `AllowlistDuplicate`, `ExpiryRequired`, `ExpiryNotInFuture`)
4. `spend_cap_lamports >= grant.spent_lamports` else `CapBelowSpent`

**Write:** replace `spend_cap_lamports`, `allowed_programs`, `expires_at_unix`, `sponsor_eligible`, `label`. Leave `spent_lamports`, `generation`, `issued_at_unix`, keys, bump.

**Emit:** `GrantRevised`

### 6.4 `revoke_grant`

Sets `revoked = true`. Does **not** close the account in v1 (SURFACE and PROGRAMS can still read final `spent_lamports`). Rent stays with the PDA until a later close instruction (not in v1).

Idempotent-fail: revoking an already-revoked grant fails `GrantRevoked` (do not emit a second event).

**Accounts**

| Account | Mut | Signer | Type | Constraints |
| --- | --- | --- | --- | --- |
| `root` | no | yes | `Signer` | `== grok_account.root` and `== grant.root` |
| `grok_account` | no | no | `Account<GrokAccount>` | PDA seeds + bump |
| `grant` | yes | no | `Account<Grant>` | PDA seeds; `grant.grok_account == grok_account.key()` |

**Args:** none.

**Write:** `grant.revoked = true`

**Emit:** `GrantRevoked` with the final `spent_lamports` and `generation`.

Expiry is **not** required to revoke (root can kill a live grant at any time). Agent cannot revoke.

### 6.5 `check_grant`

Interface PROGRAMS CPIs into **before** an intent executes. This is the consume path: on success it increments `spent_lamports`.

**v1 signer:** `grant.agent`. No session authority. A later version may accept a delegated session key; do not add it now.

**v1 allowlist mode (locked): router mode.** `allowed_programs` is the set of program IDs allowed to be passed as `target_program`. PROGRAMS (the intent router) should pass **its own program id** as `target_program` and that id should be what the human allowlisted. Inner DEX / token / system calls are PROGRAMS' problem, not this crate's. Empty allowlist ⇒ every `check_grant` fails `GrantProgramDenied` (revoke / revise / check themselves are this program's handlers and do not go through the allowlist).

`target_program` is an account so clients can require `executable`.

**Accounts**

| Account | Mut | Signer | Type | Constraints |
| --- | --- | --- | --- | --- |
| `grok_account` | no | no | `Account<GrokAccount>` | seeds `[b"grok-account", grok_account.root.as_ref()]`, bump |
| `grant` | yes | no | `Account<Grant>` | seeds `[b"grant", grok_account.key().as_ref(), agent.key().as_ref()]`, bump; `grant.grok_account == grok_account.key()`; `grant.root == grok_account.root`; `grant.agent == agent.key()` |
| `agent` | no | yes | `Signer` | must be `grant.agent` |
| `target_program` | no | no | `UncheckedAccount` | must be `executable`; must be in `grant.allowed_programs` |

No `Clock` account. Use `Clock::get()`.  
No remaining-accounts in v1. Do not pass extra metas.

**Args:** `amount_lamports: u64`

**Checks, in this order (stable for tests)**

1. `grant.revoked == false` else `GrantRevoked`
2. `now < grant.expires_at_unix` else `GrantExpired`  
   Equality (`now == expires_at_unix`) is expired.
3. `grant.agent == agent.key()` else `AgentMismatch` (also a constraint)
4. `target_program.executable == true` else `TargetNotExecutable`
5. `grant.allowed_programs` contains `target_program.key()` else `GrantProgramDenied`  
   Empty vec ⇒ always denied here.
6. `spent = grant.spent_lamports.checked_add(amount_lamports)` else `SpendOverflow`
7. `spent <= grant.spend_cap_lamports` else `GrantCapExceeded`  
   So `spend_cap_lamports == 0` allows only `amount_lamports == 0`.

**Write:** `grant.spent_lamports = spent`

**Emit:** `GrantConsumed`

`amount_lamports == 0` is valid: policy check + allowlist + expiry, spent unchanged (add zero). This is the path for call/deploy intents that spend no SOL through this cap.

**Atomicity.** `check_grant` does not invoke `target_program`. PROGRAMS must CPI this instruction in the **same transaction** as the intent body. A standalone `check_grant` signed by the agent increments spent without doing work — that is the agent burning its own cap. Third parties cannot do it without the agent signature. Document that to DEVEX; do not add an instructions-sysvar parent check in v1 (see §12). v1.1 MAY require the immediate CPI caller == `target_program` via the instructions sysvar; account metas stay the same so that is non-breaking.

---

## 7. Events

Anchor events. SURFACE indexes these. **Never** put key material, seeds, or keypair paths in events. Agent / root pubkeys are public identities.

Event discriminator = `sha256("event:<Name>")[0..8]`.

| Event | disc hex | bytes |
| --- | --- | --- |
| `AccountCreated` | `0x462706ad76c6be5b` | `70, 39, 6, 173, 118, 198, 190, 91` |
| `GrantIssued` | `0x775840af3e99897d` | `119, 88, 64, 175, 62, 153, 137, 125` |
| `GrantRevised` | `0x80e5e8f1cefd0574` | `128, 229, 232, 241, 206, 253, 5, 116` |
| `GrantRevoked` | `0xc03cfd0c6e9ec81e` | `192, 60, 253, 12, 110, 158, 200, 30` |
| `GrantConsumed` | `0x620050526f0a51f6` | `98, 0, 80, 82, 111, 10, 81, 246` |

Required by product: `AccountCreated`, `GrantIssued`, `GrantRevoked`, `GrantConsumed`.  
`GrantRevised` is included so SURFACE does not have to diff account data.

```rust
#[event]
pub struct AccountCreated {
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub created_at_unix: i64,
}

#[event]
pub struct GrantIssued {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub agent: Pubkey,
    pub spend_cap_lamports: u64,
    pub expires_at_unix: i64,
    pub sponsor_eligible: bool,
    pub generation: u32,
    pub allowed_programs: Vec<Pubkey>,
    pub label: [u8; 32],
}

#[event]
pub struct GrantRevised {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub agent: Pubkey,
    pub spend_cap_lamports: u64,
    pub spent_lamports: u64,
    pub expires_at_unix: i64,
    pub sponsor_eligible: bool,
    pub generation: u32,
    pub allowed_programs: Vec<Pubkey>,
    pub label: [u8; 32],
}

#[event]
pub struct GrantRevoked {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub root: Pubkey,
    pub agent: Pubkey,
    pub generation: u32,
    pub spent_lamports: u64,
}

#[event]
pub struct GrantConsumed {
    pub grant: Pubkey,
    pub grok_account: Pubkey,
    pub agent: Pubkey,
    pub amount_lamports: u64,
    pub spent_lamports: u64,      // new total
    pub spend_cap_lamports: u64,
    pub target_program: Pubkey,
    pub generation: u32,
}
```

Do not emit bumps. Do not emit `revoked` on consume (it would have failed).

---

## 8. Error codes

`#[error_code]` enum. **Numbers are stable.** Do not reorder. Do not reuse a retired code. Anchor will surface these as custom program errors (typically `6000 + variant` if you do not force the discriminant; **force the discriminant** so IDL and explorers stay stable across Anchor versions).

```rust
#[error_code]
pub enum GrokChainError {
    #[msg("root signer does not match GrokAccount.root")]
    UnauthorizedRoot = 0,
    #[msg("an active grant already exists for this agent")]
    GrantAlreadyActive = 1,
    #[msg("grant is revoked")]
    GrantRevoked = 2,
    #[msg("grant is expired")]
    GrantExpired = 3,
    #[msg("amount would exceed spend_cap_lamports")]
    GrantCapExceeded = 4,
    #[msg("target program is not on the allowlist")]
    GrantProgramDenied = 5,
    #[msg("signer is not the grant agent")]
    AgentMismatch = 6,
    #[msg("expires_at_unix must be non-zero")]
    ExpiryRequired = 7,
    #[msg("expires_at_unix must be strictly in the future")]
    ExpiryNotInFuture = 8,
    #[msg("allowed_programs longer than MAX_ALLOWED_PROGRAMS")]
    AllowlistTooLong = 9,
    #[msg("allowed_programs contains a duplicate")]
    AllowlistDuplicate = 10,
    #[msg("spend_cap_lamports is below spent_lamports")]
    CapBelowSpent = 11,
    #[msg("spent_lamports overflow")]
    SpendOverflow = 12,
    #[msg("target_program is not executable")]
    TargetNotExecutable = 13,
    #[msg("grant.grok_account or grant.root mismatch")]
    RootMismatch = 14,
    #[msg("grant_count overflow")]
    GrantCountOverflow = 15,
}
```

| Code | Name | When |
| --- | --- | --- |
| 0 | `UnauthorizedRoot` | wrong root signer |
| 1 | `GrantAlreadyActive` | issue on a live grant |
| 2 | `GrantRevoked` | check / revise / double-revoke |
| 3 | `GrantExpired` | check, or revise of an expired grant |
| 4 | `GrantCapExceeded` | `spent + amount > cap` |
| 5 | `GrantProgramDenied` | target not in allowlist (incl. empty list) |
| 6 | `AgentMismatch` | check_grant signer ≠ `grant.agent` |
| 7 | `ExpiryRequired` | `expires_at_unix == 0` |
| 8 | `ExpiryNotInFuture` | `expires_at_unix <= now` on issue/revise |
| 9 | `AllowlistTooLong` | `len > 8` |
| 10 | `AllowlistDuplicate` | duplicate program pubkey |
| 11 | `CapBelowSpent` | revise cap below spent |
| 12 | `SpendOverflow` | `u64` overflow |
| 13 | `TargetNotExecutable` | target account not executable |
| 14 | `RootMismatch` | denormalized root / parent mismatch |
| 15 | `GrantCountOverflow` | `grant_count + 1` overflow |

Next free code: **16**. Add only at the end.

---

## 9. Capability grant semantics

| Field | Rule |
| --- | --- |
| `spend_cap_lamports` | `u64`. **0 means no SOL spend.** Program calls still succeed if the target is allowlisted and `amount_lamports == 0`. |
| `spent_lamports` | `u64`. Only `check_grant` increments. Reset to 0 on re-issue. Never decreased by revise. |
| `allowed_programs` | `Vec<Pubkey>`, hard max **8**. **Empty = deny all `check_grant`s.** This program's own `revoke_grant` / `revise_grant` / `check_grant` handlers are not allowlist-gated (they have their own signers). |
| `expires_at_unix` | `i64` unix seconds, Solana `Clock`. **Required. Reject 0.** Live while `now < expires_at_unix`. |
| `revoked` | `bool`. Sticky until re-issue. |
| `sponsor_eligible` | `bool`. **Hook only.** This program never reads it for control flow. PROGRAMS / DEVEX may attach a paymaster elsewhere if true. No paymaster design here. |
| `label` | `[u8; 32]`. Optional display. All-zero = no label. Not authenticated as UTF-8 on-chain; clients treat invalid UTF-8 as raw bytes. Never put secrets here. |
| `generation` | Distinguishes re-issue lives on one PDA. |

**Cap math (normative)**

```
if amount_lamports == 0:
    require cap check still: 0 + spent <= cap   // always true if spent was valid
else:
    require spent.checked_add(amount) <= cap
```

A grant with `cap = 0` is a **call-only** grant.

**Allowlist math (normative)**

```
if allowed_programs is empty: DENY
if target_program not in allowed_programs: DENY
```

No implicit inclusion of `system_program`, token program, or this program.

**Expiry math (normative)**

```
issue/revise: require expires_at_unix > Clock::get().unix_timestamp
check:        require Clock::get().unix_timestamp < expires_at_unix
```

No max TTL in v1. Root is responsible for not issuing century-long grants.

---

## 10. Instruction account metas (wire)

`is_signer` / `is_writable` as the runtime sees them. PDA addresses must match seeds.

### `create_account`

| # | name | writable | signer |
| --- | --- | --- | --- |
| 0 | `root` | true | true |
| 1 | `grok_account` | true | false |
| 2 | `system_program` | false | false |

### `issue_grant`

| # | name | writable | signer |
| --- | --- | --- | --- |
| 0 | `root` | true | true |
| 1 | `grok_account` | true | false |
| 2 | `agent` | false | false |
| 3 | `grant` | true | false |
| 4 | `system_program` | false | false |

### `revise_grant`

| # | name | writable | signer |
| --- | --- | --- | --- |
| 0 | `root` | false | true |
| 1 | `grok_account` | false | false |
| 2 | `grant` | true | false |

### `revoke_grant`

| # | name | writable | signer |
| --- | --- | --- | --- |
| 0 | `root` | false | true |
| 1 | `grok_account` | false | false |
| 2 | `grant` | true | false |

### `check_grant`

| # | name | writable | signer |
| --- | --- | --- | --- |
| 0 | `grok_account` | false | false |
| 1 | `grant` | true | false |
| 2 | `agent` | false | true |
| 3 | `target_program` | false | false |

---

## 11. Security notes

1. **No key material.** Logs, events, account data, and errors contain only public keys and policy integers. Do not add seed phrases, keypair JSON, or "backup" fields. They are not part of this protocol.

2. **Agent pubkey is a public identity, not a secret.** Anyone can see who is authorized. Authorization is "this pubkey signed `check_grant` and the grant is live," not knowledge of a hidden value stored on-chain.

3. **Human never hands the agent a seed.** Root key stays on the human wallet. Agent has its own keypair, generated off-chain. This program stores `agent: Pubkey` only.

4. **Privilege.**
   - `create_account` / `issue_grant` / `revise_grant` / `revoke_grant`: **root signer** only.
   - `check_grant`: **agent signer** only (v1). Root is not required.
   - Agent cannot raise its own cap, extend its own expiry, un-revoke, or issue a sibling grant.
   - A grant cannot revise itself.

5. **Clock.** All expiry uses `Clock::get()?.unix_timestamp`. Client-supplied timestamps are ignored. Cluster clock can lag NTP; do not issue grants that expire in a few seconds if you care about that lag.

6. **Replay.** There is no off-chain signed grant blob. State is the PDA. `check_grant` is replayable in the sense that a new tx signed by the agent can consume more budget, up to the cap. That is intended. Double-submit of the same Solana tx is rejected by the runtime. `spent_lamports` is the anti-replay for budget. `generation` lets indexers drop stale reads after re-issue.

7. **Griefing `check_grant`.** Only the agent can increment `spent_lamports`. A third party cannot burn someone else's cap. The agent *can* burn its own cap by calling `check_grant` without an intent — treat as self-DoS, not theft. PROGRAMS must CPI atomically with the intent.

8. **CPI caller honesty (v1).** This program believes the `target_program` account it is given. A malicious router that is itself allowlisted can pass its own id and then call anything. That is why v1 allowlist is **router mode**: the human allowlists PROGRAMS, not every inner program. Do not pretend otherwise in client copy.

9. **PDA spoofing.** Always constrain seeds + stored bump + `grant.grok_account` + `grant.root` + `grant.agent`. Do not trust the client-supplied address alone.

10. **`init_if_needed`.** Dangerous if an attacker pre-creates the grant address with junk. Create via signed PDA `create_account` only; on re-issue require a valid `Grant` discriminator and `revoked == true`.

11. **Rent / lamports on the PDA.** This program does not custody user SOL for spending. `spend_cap_lamports` is a counter, not a vault. Moving SOL is PROGRAMS. Do not implement a vault in v1.

12. **Executable target.** `target_program` must be executable so a random data account cannot be named as a program. Upgradeable program executables (program accounts) qualify.

13. **Label / events.** `label` is attacker-controlled UTF-8 from the root. SURFACE must treat it as untrusted text (XSS, etc.). Still not a secret container.

14. **Sponsor flag.** `sponsor_eligible == true` does not move lamports and does not authorize anything in this program.

---

## 12. v1 vs later

| In this program (v1) | Not in this program |
| --- | --- |
| `GrokAccount` + `Grant` on **Solana L1** | Sequencer |
| Policy check via `check_grant` | MagicBlock / Sonic ephemeral SVM sessions |
| Agent as `check_grant` signer | Session authority / delegated signer |
| SOL lamports cap | SPL / token caps |
| Router-mode allowlist (max 8) | Per-inner-program tracing via instructions sysvar |
| `sponsor_eligible` bool | Paymaster / sponsored gas |
| Events for SURFACE | MCP, intents, Grok Build skill |
| localnet → devnet | Mainnet status, advertised program id |
| | L1 settle-back of session state |
| | Coin, stake, validators |

This program **lives on Solana L1** (devnet first) and is the **policy root** those sessions will consult. When a session runtime exists, it will CPI or preflight `check_grant` (or a later `check_grant_v2` that accepts a session authority). Do not fold session state into `GrokAccount` or `Grant` in v1.

Later, non-breaking additions (new instructions, new optional accounts at the **end** of metas, new error codes ≥ 16) are allowed. Changing seed strings, field order, space, or error numbers is a breaking change and a new major.

---

## 13. For PROGRAMS

Keep this page. This is the only CPI you need.

**When:** before executing `pay` / `swap` / `deploy` / `call`, in the same transaction.

**What you call:** `check_grant(amount_lamports)`

**How you derive accounts**

```text
program_id        = grok_chain_core   // from build, not from this spec's placeholder
(grok_account, _) = find([b"grok-account", root], program_id)
(grant, _)        = find([b"grant", grok_account, agent], program_id)
target_program    = *your* program id   // v1 router mode: the intent router
```

**CPI account metas (order is normative)**

| # | pubkey | is_mut | is_signer | notes |
| --- | --- | --- | --- | --- |
| 0 | `grok_account` | false | false | PDA |
| 1 | `grant` | **true** | false | PDA; you need write so spent can increment |
| 2 | `agent` | false | **true** | must sign the outer tx; `invoke` will see it as signer |
| 3 | `target_program` | false | false | your program account (`crate::ID`), executable |

`program_id` of the CPI is `grok_chain_core`.

**Instruction data:** `8-byte disc check_grant` + Borsh `u64 amount_lamports`.

**`amount_lamports`:** SOL this intent will spend **under this grant's cap**. `0` for call/deploy with no SOL. This is not a vault debit.

**On error:** abort the intent. Do not catch-and-continue.

| Error | Your meaning |
| --- | --- |
| `GrantRevoked` / `GrantExpired` | refuse intent; surface to human |
| `GrantCapExceeded` / `SpendOverflow` | refuse; cap exhausted |
| `GrantProgramDenied` / `TargetNotExecutable` | your program id is not allowlisted — human must `revise_grant` |
| `AgentMismatch` | wrong signer on the tx |

**Reads you may do without CPI:** `grant.sponsor_eligible`, `grant.spend_cap_lamports - grant.spent_lamports`, `grant.expires_at_unix`, `grant.generation`. Reads are not authoritative for execution; the CPI is.

**You do not:** implement paymaster here. If `sponsor_eligible` is true, DEVEX may attach fee-payer accounts **you** define. This program does not take a fee-payer.

**You do not:** pass remaining accounts to `check_grant` in v1.

**You do not:** ask this program to invoke the DEX / token program.

**Idempotency:** one `check_grant` per intent execution. Two CPIs in one tx increment twice.

**Preflight:** simulate. If it fails, do not send.

---

## 14. For DEVEX

Official MCP / intents are yours (with PROGRAMS). This crate does not parse intents.

**Human wallet (root)** signs: `create_account`, `issue_grant`, `revise_grant`, `revoke_grant`. Use a normal wallet adapter. Never export a seed into the agent runtime. Never prompt a "backup this grant" seed flow — there is nothing to back up in this program.

**Agent keypair:** created by the agent process. You submit `agent.pubkey()` to `issue_grant`. The secret stays in the agent process. This program will later require that pubkey as the `check_grant` signer. If you lose the agent key, root calls `revoke_grant` and issues a grant to a new agent pubkey (new PDA; old PDA stays revoked).

**What to show the human (approval card)**

- agent pubkey (short + copy)
- `spend_cap_lamports` (SOL, not a token ticker)
- remaining = cap − spent
- allowlist program ids (v1: the PROGRAMS router id, not a DEX name unless you map it)
- `expires_at_unix` in the user's local zone, sourced from chain after confirm
- `sponsor_eligible` as "gas may be sponsored" — not a promise this program fulfills
- `label` if non-zero, untrusted text

**PDA helpers:** §4.3. Do not cache a grant PDA across a root that you are not sure matches.

**MCP tools that are *not* this program:** `pay`, `swap`, `deploy`, `call`. Those talk to PROGRAMS. PROGRAMS talks to `check_grant`.

**Sponsored gas hook:** if `grant.sponsor_eligible` is true, you MAY attach your paymaster as the outer tx fee payer. Design of that paymaster is out of scope. If the flag is false, the agent or human pays the Solana fee as you already would.

**Do not** encode policy in MCP-only state. If it is not in the `Grant` PDA, it is not enforced.

---

## 15. Suggested Anchor `#[derive(Accounts)]` (normative shapes)

```rust
#[derive(Accounts)]
pub struct CreateAccount<'info> {
    #[account(mut)]
    pub root: Signer<'info>,
    #[account(
        init,
        payer = root,
        space = GrokAccount::SPACE,
        seeds = [b"grok-account", root.key().as_ref()],
        bump
    )]
    pub grok_account: Account<'info, GrokAccount>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ReviseGrant<'info> {
    pub root: Signer<'info>,
    #[account(
        seeds = [b"grok-account", grok_account.root.as_ref()],
        bump = grok_account.bump,
        constraint = grok_account.root == root.key() @ GrokChainError::UnauthorizedRoot,
    )]
    pub grok_account: Account<'info, GrokAccount>,
    #[account(
        mut,
        seeds = [b"grant", grok_account.key().as_ref(), grant.agent.as_ref()],
        bump = grant.bump,
        constraint = grant.grok_account == grok_account.key() @ GrokChainError::RootMismatch,
        constraint = grant.root == grok_account.root @ GrokChainError::RootMismatch,
    )]
    pub grant: Account<'info, Grant>,
}

// RevokeGrant: same accounts as ReviseGrant
// CheckGrant: see §6.5
```

`IssueGrant` should follow §6.2 (init vs re-issue). Tests must cover both paths.

---

## 16. Done when (first Anchor implementation)

Localnet, then the same tests on **devnet** once a real `declare_id!` exists. No mainnet bar.

- [ ] Crate `grok_chain_core` builds with Anchor. `declare_id!` is a keypair you generated — not the placeholder, not advertised as live.
- [ ] `GrokAccount::SPACE == 53`, `Grant::SPACE == 435`, field order matches §5.
- [ ] PDA seeds match §4 exactly (`grok-account` + root; `grant` + grok_account + agent).
- [ ] `create_account` — root signer, event `AccountCreated`, second create fails.
- [ ] `issue_grant` — cap, allowlist (0..8), expiry, label, `sponsor_eligible`; agent does not sign; event `GrantIssued`; `generation == 1`.
- [ ] `issue_grant` rejects `expires_at_unix == 0`, expiry `<= now`, allowlist `len > 8`, duplicates.
- [ ] `issue_grant` on an active grant fails `GrantAlreadyActive`.
- [ ] `revoke_grant` — only root; `revoked == true`; event `GrantRevoked`; double-revoke fails; account **not** closed.
- [ ] `issue_grant` on a revoked PDA re-issues: `generation += 1`, `spent_lamports == 0`, `revoked == false`.
- [ ] `revise_grant` — root can raise and lower cap (not below spent), extend and shorten expiry (still `> now`), add/remove programs; agent cannot revise; event `GrantRevised`.
- [ ] `revise_grant` on expired or revoked grant fails.
- [ ] `check_grant` — agent signer; increments `spent_lamports`; event `GrantConsumed`.
- [ ] `check_grant` fails: expired, revoked, over cap, empty allowlist, program not allowlisted, non-executable target, wrong agent, `u64` overflow.
- [ ] `check_grant` with `amount == 0` and `cap == 0` succeeds if target allowlisted.
- [ ] `sponsor_eligible` is stored and emitted and **never** branches in this program.
- [ ] No test, log, or event prints a seed phrase, private key, or backup file.
- [ ] PROGRAMS can CPI `check_grant` from a fixture program using the metas in §13. Intent-less standalone consume by the agent increments spent (documented self-DoS).
- [ ] IDL committed. SURFACE can decode the five events from a localnet tx.
- [ ] Same create / issue / check / revoke path run against **devnet** (devnet program id still not a product claim).

That is v1. Stop there.

---

## 17. Test vectors (minimal)

Use any root/agent keypairs. These are **not** wallets to import; they are unit fixtures.

1. `expires_at_unix = 0` → `ExpiryRequired`
2. `expires_at_unix = now` on issue → `ExpiryNotInFuture`
3. allowlist 9 keys → `AllowlistTooLong`
4. allowlist `[P, P]` → `AllowlistDuplicate`
5. `cap = 1_000`, `check(600)`, `check(400)` succeed; `check(1)` → `GrantCapExceeded`; `spent == 1_000`
6. `cap = 0`, `check(0, P)` ok if `P` allowlisted; `check(1, P)` → `GrantCapExceeded`
7. empty allowlist, `check(0, P)` → `GrantProgramDenied`
8. warp clock past expiry → `GrantExpired`
9. revoke then check → `GrantRevoked`
10. revoke then issue → `generation == 2`, `spent == 0`, check works again
11. agent B cannot `check_grant` grant issued to agent A
12. non-root cannot issue / revise / revoke

Clock in tests: `solana_program_test` / Bankclient warp, or Anchor `Clock` via `context.warp_to_slot` plus a known unix ts. Do not sleep real time.

---

*CORE · Grok Chain identity layer · v1 spec. Implementation follows this file; this file does not follow the implementation.*
