# Project Context — Summer of Bitcoin 2026

## Who This Is For
**Kotesh Murugan** — applying to Summer of Bitcoin fellowship.
**Project:** "Interactive Transaction (Dual Funding) Fuzzing"
**Mentor:** Matt Morehouse (smite maintainer)

---

## The Goal

Get selected for Summer of Bitcoin by demonstrating deep knowledge of:
1. BOLT 2 dual funding protocol (interactive transaction construction)
2. Rust + Bitcoin transaction structure
3. Fuzzing with AFL++ Nyx mode against Lightning implementations

The **actual deliverable** for the fellowship is building a fuzzer inside the **smite** repo that fuzzes CLN, Eclair, LDK, and LND's dual funding implementations.

---

## What This Repo Is

A **standalone complete BOLT 2 dual funding implementation on Bitcoin signet** — built as proof-of-knowledge for the proposal.

It proves to Matt Morehouse that Kotesh understands:
- Every BOLT 2 message at the wire level
- State machine rules (serial ID parity, valid transitions)
- Real Bitcoin transaction construction (BIP143, P2WSH multisig)
- The full negotiation flow end-to-end

**Reference in proposal as:** *"To validate my understanding I built a complete standalone implementation of BOLT 2 dual funding on signet — [link]"*

---

## What's Built Here

### BOLT 2 Message Codecs (all 11)
- `open_channel2` (type 64)
- `accept_channel2` (type 65)
- `tx_add_input` (type 66)
- `tx_add_output` (type 67)
- `tx_remove_input` (type 68)
- `tx_remove_output` (type 69)
- `tx_complete` (type 70)
- `tx_signatures` (type 71)
- `tx_init_rbf` (type 72)
- `tx_ack_rbf` (type 73)
- `tx_abort` (type 74)

### State Machines
- `InitiatorSM` — enforces even serial IDs, valid state transitions
- `ResponderSM` — enforces odd serial IDs, signs first per BOLT 2
- `DualFundingSession` — orchestrates full negotiation
- RBF state machine (tx_init_rbf → tx_ack_rbf → re-negotiate)
- tx_remove_input / tx_remove_output with serial ID tracking

### Real Bitcoin (signet)
- BIP143 P2WPKH signing (SIGHASH_ALL for Bob, SIGHASH_ANYONECANPAY|NONE for Alice pre-signing)
- BOLT 3 P2WSH 2-of-2 multisig funding output (lexicographic key sort)
- Cooperative close (P2WSH witness: OP_0 + sig_min + sig_max + redeem_script)
- Esplora API client (mutinynet.com)
- HKDF-SHA256 deterministic wallet derivation

### CLI Commands
```bash
cargo run -- fund --initiator-sats 20000 --responder-sats 10000
cargo run -- alice-fund --sats 20000          # saves alice_partial.json
cargo run -- bob-fund --sats 10000            # reads alice_partial.json, broadcasts, saves channel_state.json
cargo run -- close                             # auto-reads channel_state.json
cargo run -- rbf --new-feerate-kw 5000 --initiator-sats 20000 --responder-sats 10000
cargo run -- status --txid <txid> --watch
cargo run -- broadcast --tx-hex <hex>
cargo run -- simulate
cargo run -- encode 66
cargo run -- decode <hex>
```

All commands support `--json` flag for machine-readable output.

### Tests
**108 tests passing** covering:
- All message codec roundtrips
- State machine transitions and error cases
- Serial ID parity enforcement
- tx_remove add/remove tracking
- Fee estimation
- Wallet derivation

---

## What the Fellowship Actually Requires

### Competency Test (must submit with proposal)
1. Run AFL++ Nyx fuzzing on any smite target, generate coverage report
2. Describe the BOLT 2 interactive-tx state machine
3. Write a Rust function building a Bitcoin tx with bitcoin crate

### Fellowship Deliverables
1. All 11 BOLT 2 codecs in smite (most already exist from prior PRs)
2. IR operations for each message type in `smite-ir/`
3. `InteractiveTxGenerator` — generates valid tx_add/remove sequences converging on tx_complete
4. `InteractiveTxSetup` snapshot variant for mid-negotiation fuzzing
5. End-to-end Nyx fuzzing against CLN, Eclair, LDK with coverage analysis
6. Stretch: RBF fuzzing + splice operations

---

## GCE VM for Fuzzing

### New VM (active)
```
Machine: n2-standard-4 (4 vCPU, 16 GB RAM)
Region: asia-south1 (Mumbai)
OS: Ubuntu 22.04 LTS x86/64
Disk: 100 GB
```

### CRITICAL: Verify KVM after SSH
```bash
ls -la /dev/kvm
# Must show: crw-rw-rw- ... /dev/kvm
# If this file doesn't exist, Nyx mode won't work
```

### Full VM Setup Script (run top to bottom on new VM)
```bash
# 1. System deps
sudo apt update && sudo apt install -y \
  build-essential git curl wget docker.io \
  llvm-14 clang-14 lld-14 \
  libstdc++-11-dev libc++-14-dev
sudo usermod -aG docker $USER
newgrp docker

# 2. AFL++
cd ~
git clone https://github.com/AFLplusplus/AFLplusplus.git
cd AFLplusplus && make

# 3. smite
cd ~
git clone https://github.com/morehouse/smite.git
cd smite

# 4. Build Docker target (10 min)
export TARGET=lnd
export SCENARIO=encrypted_bytes
docker build -t smite-$TARGET-$SCENARIO \
  -f workloads/$TARGET/Dockerfile \
  --build-arg SCENARIO=$SCENARIO .

# 5. Enable KVM backdoor
./scripts/enable-vmware-backdoor.sh

# 6. Setup Nyx sharedir
./scripts/setup-nyx.sh /tmp/smite-nyx \
  smite-$TARGET-$SCENARIO ~/AFLplusplus

# 7. Create seed + start fuzzing
mkdir -p /tmp/smite-seeds
echo 'AAAA' > /tmp/smite-seeds/seed1
~/AFLplusplus/afl-fuzz -X \
  -i /tmp/smite-seeds \
  -o /tmp/smite-out \
  -- /tmp/smite-nyx
```

Let it run **30+ minutes minimum**. Screenshot the AFL++ stats screen.
This is the competency test proof.

---

## smite Repo Structure (on VM at ~/smite)

```
smite/           ← core fuzzing library
smite-ir/        ← Intermediate Representation (dual funding IR goes HERE)
smite-nyx-sys/   ← Nyx hypervisor bindings
smite-scenarios/ ← fuzzing scenarios
workloads/       ← Docker targets (lnd, ldk, cln, eclair)
scripts/         ← setup-nyx.sh, enable-vmware-backdoor.sh
```

Key files to study:
- `smite-ir/src/` — existing IR operations (model new ones on these)
- `workloads/lnd/Dockerfile` — how targets are packaged
- `scripts/setup-nyx.sh` — how Nyx shareirs are created

---

## Key Links

- **smite repo:** https://github.com/morehouse/smite
- **smite IR design:** https://github.com/morehouse/smite/issues/5
- **BOLT 2 spec:** https://github.com/lightning/bolts/blob/master/02-peer-protocol.md#interactive-transaction-construction
- **Mutinynet faucet:** https://faucet.mutinynet.com
- **Mutinynet explorer:** https://mutinynet.com

---

## Immediate TODO (in order)

- [ ] SSH into new GCE VM, verify `/dev/kvm` exists
- [ ] Run full VM setup script above
- [ ] Run AFL++ Nyx fuzzing for 30+ min, screenshot stats
- [ ] Generate coverage report
- [ ] Write BOLT 2 state machine table (for proposal)
- [ ] Write InteractiveTxGenerator design doc (for proposal)
- [ ] Write 5-10 bug hypotheses for CLN/Eclair/LDK (for proposal)
- [ ] Write week-by-week timeline (for proposal)
- [ ] Submit proposal with fuzzing proof + this repo as evidence

---

## History / Notes

- Old VM (`instance-20260409-073215`) was E2 machine type — **does not support KVM**. Deleted.
- New VM is N2 machine type — supports KVM/nested virtualization.
- AFL++ was already built on old VM (~/AFLplusplus) but needs to be rebuilt on new VM.
- smite Docker image `smite-lnd-encrypted_bytes` (446MB) was built on old VM — needs rebuild.
- 1 PR already merged into smite: open_channel2 codec (type 64).
