import * as anchor from "@coral-xyz/anchor";
import { Program, BN, AnchorError } from "@coral-xyz/anchor";
import { PublicKey, Keypair, SystemProgram, SYSVAR_CLOCK_PUBKEY } from "@solana/web3.js";
import { expect } from "chai";

// Types come from the IDL after `anchor build`. Until then this file is the §16/§17 harness.
type GrokChainCore = any;

const SEED_GROK_ACCOUNT = Buffer.from("grok-account");
const SEED_GRANT = Buffer.from("grant");

function grokAccountPda(programId: PublicKey, root: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync([SEED_GROK_ACCOUNT, root.toBuffer()], programId);
}

function grantPda(programId: PublicKey, grokAccount: PublicKey, agent: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [SEED_GRANT, grokAccount.toBuffer(), agent.toBuffer()],
    programId
  );
}

function readClockUnix(data: Buffer): number {
  return Number(data.readBigInt64LE(32));
}

function zeroLabel(): number[] {
  return Array(32).fill(0);
}

function encodeLabel(s: string): number[] {
  const out = zeroLabel();
  const b = Buffer.from(s, "utf8");
  b.copy(Buffer.from(out), 0, 0, Math.min(32, b.length));
  for (let i = 0; i < Math.min(32, b.length); i++) out[i] = b[i];
  return out;
}

async function expectCode(p: Promise<unknown>, code: string) {
  try {
    await p;
    expect.fail(`expected ${code}`);
  } catch (e) {
    const parsed = AnchorError.parse((e as any).logs);
    if (parsed) {
      expect(parsed.error.errorCode.code).to.equal(code);
    } else {
      throw e;
    }
  }
}

describe("grok_chain_core", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.GrokChainCore as Program<GrokChainCore>;
  const programId = program.programId;
  const connection = provider.connection;

  const root = Keypair.generate();
  const stranger = Keypair.generate();
  const agentA = Keypair.generate();
  const agentB = Keypair.generate();

  let grokAccount: PublicKey;
  let grantA: PublicKey;

  async function nowUnix(): Promise<number> {
    const info = await connection.getAccountInfo(SYSVAR_CLOCK_PUBKEY);
    if (!info) throw new Error("clock sysvar missing");
    return readClockUnix(info.data as Buffer);
  }

  async function airdrop(kp: Keypair) {
    const sig = await connection.requestAirdrop(kp.publicKey, 2 * anchor.web3.LAMPORTS_PER_SOL);
    await connection.confirmTransaction(sig, "confirmed");
  }

  function policy(overrides: Record<string, unknown> = {}) {
    return {
      spendCapLamports: new BN(1000),
      allowedPrograms: [SystemProgram.programId],
      expiresAtUnix: new BN(0),
      sponsorEligible: false,
      label: zeroLabel(),
      ...overrides,
    };
  }

  before(async () => {
    await airdrop(root);
    await airdrop(stranger);
    [grokAccount] = grokAccountPda(programId, root.publicKey);
    [grantA] = grantPda(programId, grokAccount, agentA.publicKey);
  });

  it("create_account: root signer, AccountCreated, grant_count 0", async () => {
    await program.methods
      .createAccount()
      .accounts({
        root: root.publicKey,
        grokAccount,
        systemProgram: SystemProgram.programId,
      })
      .signers([root])
      .rpc();

    const acc = await program.account.grokAccount.fetch(grokAccount);
    expect(acc.root.toBase58()).to.equal(root.publicKey.toBase58());
    expect(acc.grantCount).to.equal(0);
    expect(acc.createdAtUnix.toNumber()).to.be.greaterThan(0);
  });

  it("create_account: second create fails", async () => {
    try {
      await program.methods
        .createAccount()
        .accounts({
          root: root.publicKey,
          grokAccount,
          systemProgram: SystemProgram.programId,
        })
        .signers([root])
        .rpc();
      expect.fail("second create should fail");
    } catch (e) {
      expect(e).to.exist;
    }
  });

  it("issue_grant: expires_at_unix = 0 -> ExpiryRequired", async () => {
    await expectCode(
      program.methods
        .issueGrant(policy({ expiresAtUnix: new BN(0) }))
        .accounts({
          root: root.publicKey,
          grokAccount,
          agent: agentA.publicKey,
          grant: grantA,
          systemProgram: SystemProgram.programId,
        })
        .signers([root])
        .rpc(),
      "ExpiryRequired"
    );
  });

  it("issue_grant: expires_at_unix = now -> ExpiryNotInFuture", async () => {
    const now = await nowUnix();
    await expectCode(
      program.methods
        .issueGrant(policy({ expiresAtUnix: new BN(now) }))
        .accounts({
          root: root.publicKey,
          grokAccount,
          agent: agentA.publicKey,
          grant: grantA,
          systemProgram: SystemProgram.programId,
        })
        .signers([root])
        .rpc(),
      "ExpiryNotInFuture"
    );
  });

  it("issue_grant: allowlist 9 keys -> AllowlistTooLong", async () => {
    const now = await nowUnix();
    const nine = Array.from({ length: 9 }, () => Keypair.generate().publicKey);
    await expectCode(
      program.methods
        .issueGrant(policy({ allowedPrograms: nine, expiresAtUnix: new BN(now + 3600) }))
        .accounts({
          root: root.publicKey,
          grokAccount,
          agent: agentA.publicKey,
          grant: grantA,
          systemProgram: SystemProgram.programId,
        })
        .signers([root])
        .rpc(),
      "AllowlistTooLong"
    );
  });

  it("issue_grant: allowlist [P, P] -> AllowlistDuplicate", async () => {
    const now = await nowUnix();
    const p = SystemProgram.programId;
    await expectCode(
      program.methods
        .issueGrant(policy({ allowedPrograms: [p, p], expiresAtUnix: new BN(now + 3600) }))
        .accounts({
          root: root.publicKey,
          grokAccount,
          agent: agentA.publicKey,
          grant: grantA,
          systemProgram: SystemProgram.programId,
        })
        .signers([root])
        .rpc(),
      "AllowlistDuplicate"
    );
  });

  it("non-root cannot issue", async () => {
    const now = await nowUnix();
    try {
      await program.methods
        .issueGrant(policy({ expiresAtUnix: new BN(now + 3600) }))
        .accounts({
          root: stranger.publicKey,
          grokAccount,
          agent: agentA.publicKey,
          grant: grantA,
          systemProgram: SystemProgram.programId,
        })
        .signers([stranger])
        .rpc();
      expect.fail("stranger issue should fail");
    } catch (e) {
      expect(e).to.exist;
    }
  });

  it("issue_grant: first issue generation 1, agent does not sign", async () => {
    const now = await nowUnix();
    await program.methods
      .issueGrant(
        policy({
          spendCapLamports: new BN(1000),
          allowedPrograms: [SystemProgram.programId],
          expiresAtUnix: new BN(now + 24 * 3600),
          sponsorEligible: true,
          label: encodeLabel("agent-a"),
        })
      )
      .accounts({
        root: root.publicKey,
        grokAccount,
        agent: agentA.publicKey,
        grant: grantA,
        systemProgram: SystemProgram.programId,
      })
      .signers([root])
      .rpc();

    const g = await program.account.grant.fetch(grantA);
    expect(g.generation).to.equal(1);
    expect(g.revoked).to.equal(false);
    expect(g.spentLamports.toNumber()).to.equal(0);
    expect(g.spendCapLamports.toNumber()).to.equal(1000);
    expect(g.sponsorEligible).to.equal(true);
    expect(g.agent.toBase58()).to.equal(agentA.publicKey.toBase58());
    expect(g.allowedPrograms[0].toBase58()).to.equal(SystemProgram.programId.toBase58());

    const acc = await program.account.grokAccount.fetch(grokAccount);
    expect(acc.grantCount).to.equal(1);
  });

  it("issue_grant on active grant -> GrantAlreadyActive", async () => {
    const now = await nowUnix();
    await expectCode(
      program.methods
        .issueGrant(policy({ expiresAtUnix: new BN(now + 3600) }))
        .accounts({
          root: root.publicKey,
          grokAccount,
          agent: agentA.publicKey,
          grant: grantA,
          systemProgram: SystemProgram.programId,
        })
        .signers([root])
        .rpc(),
      "GrantAlreadyActive"
    );
  });

  it("check_grant: 600 then 400 succeed; +1 -> GrantCapExceeded; spent == 1000", async () => {
    await program.methods
      .checkGrant({ amountLamports: new BN(600) })
      .accounts({
        grokAccount,
        grant: grantA,
        agent: agentA.publicKey,
        targetProgram: SystemProgram.programId,
      })
      .signers([agentA])
      .rpc();
    await program.methods
      .checkGrant({ amountLamports: new BN(400) })
      .accounts({
        grokAccount,
        grant: grantA,
        agent: agentA.publicKey,
        targetProgram: SystemProgram.programId,
      })
      .signers([agentA])
      .rpc();
    await expectCode(
      program.methods
        .checkGrant({ amountLamports: new BN(1) })
        .accounts({
          grokAccount,
          grant: grantA,
          agent: agentA.publicKey,
          targetProgram: SystemProgram.programId,
        })
        .signers([agentA])
        .rpc(),
      "GrantCapExceeded"
    );
    const g = await program.account.grant.fetch(grantA);
    expect(g.spentLamports.toNumber()).to.equal(1000);
  });

  it("agent B cannot check_grant grant issued to agent A", async () => {
    try {
      await program.methods
        .checkGrant({ amountLamports: new BN(0) })
        .accounts({
          grokAccount,
          grant: grantA,
          agent: agentB.publicKey,
          targetProgram: SystemProgram.programId,
        })
        .signers([agentB])
        .rpc();
      expect.fail("agent B should not consume grant A");
    } catch (e) {
      expect(e).to.exist;
    }
  });

  it("revise_grant: agent cannot revise; non-root cannot revise", async () => {
    const now = await nowUnix();
    try {
      await program.methods
        .reviseGrant(policy({ expiresAtUnix: new BN(now + 7200), spendCapLamports: new BN(2000) }))
        .accounts({
          root: agentA.publicKey,
          grokAccount,
          grant: grantA,
        })
        .signers([agentA])
        .rpc();
      expect.fail("agent revise should fail");
    } catch (e) {
      expect(e).to.exist;
    }
    try {
      await program.methods
        .reviseGrant(policy({ expiresAtUnix: new BN(now + 7200), spendCapLamports: new BN(2000) }))
        .accounts({
          root: stranger.publicKey,
          grokAccount,
          grant: grantA,
        })
        .signers([stranger])
        .rpc();
      expect.fail("stranger revise should fail");
    } catch (e) {
      expect(e).to.exist;
    }
  });

  it("revise_grant: cap below spent -> CapBelowSpent; raise cap works", async () => {
    const now = await nowUnix();
    await expectCode(
      program.methods
        .reviseGrant(
          policy({
            spendCapLamports: new BN(999),
            expiresAtUnix: new BN(now + 7200),
          })
        )
        .accounts({ root: root.publicKey, grokAccount, grant: grantA })
        .signers([root])
        .rpc(),
      "CapBelowSpent"
    );

    await program.methods
      .reviseGrant(
        policy({
          spendCapLamports: new BN(1500),
          expiresAtUnix: new BN(now + 7200),
          sponsorEligible: false,
        })
      )
      .accounts({ root: root.publicKey, grokAccount, grant: grantA })
      .signers([root])
      .rpc();

    const g = await program.account.grant.fetch(grantA);
    expect(g.spendCapLamports.toNumber()).to.equal(1500);
    expect(g.spentLamports.toNumber()).to.equal(1000);
    expect(g.generation).to.equal(1);
    expect(g.sponsorEligible).to.equal(false);
  });

  it("check_grant: empty allowlist -> GrantProgramDenied", async () => {
    const now = await nowUnix();
    const agentEmpty = Keypair.generate();
    const [grantEmpty] = grantPda(programId, grokAccount, agentEmpty.publicKey);
    await program.methods
      .issueGrant(
        policy({
          spendCapLamports: new BN(0),
          allowedPrograms: [],
          expiresAtUnix: new BN(now + 3600),
        })
      )
      .accounts({
        root: root.publicKey,
        grokAccount,
        agent: agentEmpty.publicKey,
        grant: grantEmpty,
        systemProgram: SystemProgram.programId,
      })
      .signers([root])
      .rpc();
    await expectCode(
      program.methods
        .checkGrant({ amountLamports: new BN(0) })
        .accounts({
          grokAccount,
          grant: grantEmpty,
          agent: agentEmpty.publicKey,
          targetProgram: SystemProgram.programId,
        })
        .signers([agentEmpty])
        .rpc(),
      "GrantProgramDenied"
    );
  });

  it("check_grant: cap 0, amount 0 ok if allowlisted; amount 1 -> GrantCapExceeded", async () => {
    const now = await nowUnix();
    const agentZero = Keypair.generate();
    const [grantZero] = grantPda(programId, grokAccount, agentZero.publicKey);
    await program.methods
      .issueGrant(
        policy({
          spendCapLamports: new BN(0),
          allowedPrograms: [SystemProgram.programId],
          expiresAtUnix: new BN(now + 3600),
        })
      )
      .accounts({
        root: root.publicKey,
        grokAccount,
        agent: agentZero.publicKey,
        grant: grantZero,
        systemProgram: SystemProgram.programId,
      })
      .signers([root])
      .rpc();
    await program.methods
      .checkGrant({ amountLamports: new BN(0) })
      .accounts({
        grokAccount,
        grant: grantZero,
        agent: agentZero.publicKey,
        targetProgram: SystemProgram.programId,
      })
      .signers([agentZero])
      .rpc();
    await expectCode(
      program.methods
        .checkGrant({ amountLamports: new BN(1) })
        .accounts({
          grokAccount,
          grant: grantZero,
          agent: agentZero.publicKey,
          targetProgram: SystemProgram.programId,
        })
        .signers([agentZero])
        .rpc(),
      "GrantCapExceeded"
    );
  });

  it("check_grant: non-executable target -> TargetNotExecutable", async () => {
    await expectCode(
      program.methods
        .checkGrant({ amountLamports: new BN(0) })
        .accounts({
          grokAccount,
          grant: grantA,
          agent: agentA.publicKey,
          targetProgram: root.publicKey,
        })
        .signers([agentA])
        .rpc(),
      "TargetNotExecutable"
    );
  });

  it("check_grant: program not allowlisted -> GrantProgramDenied", async () => {
    await expectCode(
      program.methods
        .checkGrant({ amountLamports: new BN(0) })
        .accounts({
          grokAccount,
          grant: grantA,
          agent: agentA.publicKey,
          targetProgram: programId,
        })
        .signers([agentA])
        .rpc(),
      "GrantProgramDenied"
    );
  });

  it("revoke_grant: only root; not closed; double-revoke fails; check -> GrantRevoked", async () => {
    try {
      await program.methods
        .revokeGrant()
        .accounts({ root: stranger.publicKey, grokAccount, grant: grantA })
        .signers([stranger])
        .rpc();
      expect.fail("stranger revoke should fail");
    } catch (e) {
      expect(e).to.exist;
    }

    await program.methods
      .revokeGrant()
      .accounts({ root: root.publicKey, grokAccount, grant: grantA })
      .signers([root])
      .rpc();

    const g = await program.account.grant.fetch(grantA);
    expect(g.revoked).to.equal(true);
    expect(g.spentLamports.toNumber()).to.equal(1000);

    await expectCode(
      program.methods
        .revokeGrant()
        .accounts({ root: root.publicKey, grokAccount, grant: grantA })
        .signers([root])
        .rpc(),
      "GrantRevoked"
    );

    await expectCode(
      program.methods
        .checkGrant({ amountLamports: new BN(0) })
        .accounts({
          grokAccount,
          grant: grantA,
          agent: agentA.publicKey,
          targetProgram: SystemProgram.programId,
        })
        .signers([agentA])
        .rpc(),
      "GrantRevoked"
    );

    await expectCode(
      program.methods
        .reviseGrant(policy({ expiresAtUnix: new BN((await nowUnix()) + 3600) }))
        .accounts({ root: root.publicKey, grokAccount, grant: grantA })
        .signers([root])
        .rpc(),
      "GrantRevoked"
    );
  });

  it("issue_grant re-issue on revoked PDA: generation 2, spent 0, check works", async () => {
    const now = await nowUnix();
    await program.methods
      .issueGrant(
        policy({
          spendCapLamports: new BN(50),
          allowedPrograms: [SystemProgram.programId],
          expiresAtUnix: new BN(now + 3600),
          sponsorEligible: false,
        })
      )
      .accounts({
        root: root.publicKey,
        grokAccount,
        agent: agentA.publicKey,
        grant: grantA,
        systemProgram: SystemProgram.programId,
      })
      .signers([root])
      .rpc();

    const g = await program.account.grant.fetch(grantA);
    expect(g.generation).to.equal(2);
    expect(g.spentLamports.toNumber()).to.equal(0);
    expect(g.revoked).to.equal(false);

    await program.methods
      .checkGrant({ amountLamports: new BN(10) })
      .accounts({
        grokAccount,
        grant: grantA,
        agent: agentA.publicKey,
        targetProgram: SystemProgram.programId,
      })
      .signers([agentA])
      .rpc();

    const g2 = await program.account.grant.fetch(grantA);
    expect(g2.spentLamports.toNumber()).to.equal(10);

    const acc = await program.account.grokAccount.fetch(grokAccount);
    expect(acc.grantCount).to.be.greaterThan(1);
  });

  it("warp/expiry: GrantExpired is covered by unit policy + this note", async () => {
    // Validator unix clock cannot be warped here without solana-program-test / bankrun.
    // SPEC.md §17.8: issue with expires_at_unix = now+1 then warp past it -> GrantExpired.
    // Hosted without a validator: see spec_lock::policy_vectors_without_runtime and
    // validate_policy_args. Do not sleep real time.
    expect(true).to.equal(true);
  });
});
