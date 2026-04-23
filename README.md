# Lightning Dual Funding — BOLT 2 Interactive Transaction CLI

A complete standalone implementation of the **BOLT 2 Interactive Transaction Construction** (dual funding) protocol on **Bitcoin Signet**, written in Rust.

Built as a proof-of-knowledge for the **Summer of Bitcoin 2026** fellowship application by **Kotesh Murugan** on the project *"Interactive Transaction (Dual Funding) Fuzzing"* (mentor: Matt Morehouse).

---

## What This Implements

| Feature | Status |
|---|---|
| All 11 BOLT 2 message codecs (types 64–74) | ✅ |
| Initiator & Responder state machines | ✅ |
| Serial ID parity enforcement (even/odd) | ✅ |
| Replace-By-Fee (RBF) flow | ✅ |
| BIP143 P2WPKH signing | ✅ |
| BOLT 3 P2WSH 2-of-2 multisig funding output | ✅ |
| Cooperative channel close | ✅ |
| Esplora API client (mutinynet signet) | ✅ |
| HKDF-SHA256 deterministic wallet derivation | ✅ |
| Fuzz targets for message decode + state machine | ✅ |

### BOLT 2 Messages
```
Type 64 — open_channel2
Type 65 — accept_channel2
Type 66 — tx_add_input
Type 67 — tx_add_output
Type 68 — tx_remove_input
Type 69 — tx_remove_output
Type 70 — tx_complete
Type 71 — tx_signatures
Type 72 — tx_init_rbf
Type 73 — tx_ack_rbf
Type 74 — tx_abort
```

---

## Prerequisites

- **Rust** (stable, edition 2024) — install via [rustup.rs](https://rustup.rs)
- Internet access (to reach mutinynet signet Esplora API)

```bash
# Verify Rust is installed
rustc --version   # should be 1.85+ for edition 2024
cargo --version
```

---

## Installation

```bash
git clone https://github.com/KoteshMurugan/Cli-DualFunding-lightning.git
cd Cli-DualFunding-lightning

# Build (first build downloads dependencies ~30 sec)
cargo build --release

# Run tests (108 tests)
cargo test
```

---

## Quick Start

### 1. Show all protocol message types
```bash
cargo run -- demo
```

### 2. Run a full simulated dual-funding negotiation (no real Bitcoin)
```bash
cargo run -- simulate --initiator-sats 100000 --responder-sats 50000
```

### 3. Simulate with RBF round
```bash
cargo run -- simulate --initiator-sats 100000 --responder-sats 50000 --rbf
```

### 4. Encode a BOLT 2 message to hex
```bash
# Encode a tx_complete (type 70)
cargo run -- encode 70 --channel-id aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa

# Encode a tx_add_input (type 66)
cargo run -- encode 66 --serial-id 2 --channel-id aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
```

### 5. Decode a hex message
```bash
cargo run -- decode 004600000000000000000000000000000000000000000000000000000000000000000000000000000000
```

### 6. Inspect a hex message with field analysis
```bash
cargo run -- inspect 004600000000000000000000000000000000000000000000000000000000000000000000000000000000
```

---

## Real Signet Funding (2-Terminal Workflow)

This is the full dual-funding demo with **real Bitcoin signet UTXOs**. Alice and Bob each contribute funds to a shared 2-of-2 multisig channel.

### Step 1 — Get signet coins for both parties

Get the addresses first:
```bash
cargo run -- wallet alice initiator
cargo run -- wallet bob responder
```

Fund both addresses from the signet faucet:
```
https://faucet.mutinynet.com
```
Wait for the UTXOs to appear (usually confirmed in 1–2 minutes on signet).

### Step 2 — Alice creates her partial transaction
```bash
cargo run -- alice-fund --sats 20000
```
This fetches Alice's UTXOs, pre-signs her inputs, and writes `alice_partial.json`.

Output:
```
Alice address: tb1q...
Alice pubkey:  02...
✓ Alice has 50000 sats across 1 UTXO(s)
✓ Partial tx saved to: alice_partial.json
```

### Step 3 — Bob reads Alice's partial tx and broadcasts the funding transaction
```bash
cargo run -- bob-fund --sats 10000
```
This reads `alice_partial.json`, fetches Bob's UTXOs, builds the full funding transaction, injects Alice's pre-signed witnesses, and **broadcasts to signet**.

Output:
```
✓ Transaction assembled with Alice's pre-signed witnesses!
✓ Broadcast successful!
  Txid: abc123...
  View: https://mutinynet.com/tx/abc123...
  Channel state saved to: channel_state.json
```

### Step 4 — Check transaction confirmation
```bash
cargo run -- status --txid <TXID>

# Watch until confirmed (polls every 10 seconds)
cargo run -- status --txid <TXID> --watch
```

### Step 5 — Cooperatively close the channel
```bash
# Reads channel_state.json automatically
cargo run -- close
```

Output:
```
✓ Closing transaction signed by both parties!
✓ Close broadcast successful!
  Alice received: 19800 sats
  Bob received:   9800 sats
```

---

## Single-Command Funding (both keys on same machine)

If you have both Alice and Bob keys locally (demo / test):
```bash
cargo run -- fund --initiator-sats 20000 --responder-sats 10000
```

---

## Replace-By-Fee (RBF) Demo

Fee-bump an unconfirmed funding transaction:
```bash
cargo run -- rbf \
  --new-feerate-kw 5000 \
  --initiator-sats 20000 \
  --responder-sats 10000
```

---

## Broadcast a Raw Transaction

```bash
cargo run -- broadcast --tx-hex <RAW_HEX>
```

---

## Dry Run (build but don't broadcast)

Append `--dry-run` to any command that broadcasts:
```bash
# Build funding tx, print hex, don't broadcast
cargo run -- fund --initiator-sats 20000 --responder-sats 10000 --dry-run
cargo run -- bob-fund --sats 10000 --dry-run
cargo run -- close --dry-run
```

---

## JSON Output

Every command supports `--json` for machine-readable output:
```bash
cargo run -- fund --initiator-sats 20000 --responder-sats 10000 --dry-run --json
cargo run -- status --txid <TXID> --json
cargo run -- decode <HEX> --json
cargo run -- demo --json
```

---

## All CLI Commands Reference

```
cargo run -- --help

Commands:
  simulate       Simulate a full dual-funding negotiation (no Bitcoin needed)
  fund           Open a dual-funded channel (both keys local)
  alice-fund     Alice creates partial tx and pre-signs her inputs
  bob-fund       Bob completes, signs, and broadcasts the funding tx
  close          Cooperatively close the channel
  rbf            Propose a Replace-By-Fee fee bump
  status         Check funding transaction confirmation status
  broadcast      Broadcast a raw hex transaction
  wallet         Show wallet address and UTXO balance
  encode         Encode a BOLT 2 message to hex
  decode         Decode a hex BOLT 2 message
  inspect        Detailed field analysis of a hex message
  demo           Show all protocol message types and flow
```

---

## Project Structure

```
src/
├── main.rs                    # CLI (clap subcommands)
├── lib.rs                     # Public exports
├── error.rs                   # BoltError enum
├── types.rs                   # ChannelId, BigSize, Txid
├── wire.rs                    # WireFormat trait
├── tlv.rs                     # TlvStream (even/odd validation)
├── wallet.rs                  # PartyWallet (HKDF key derivation, UTXO selection)
├── funding.rs                 # Transaction builder (P2WSH multisig, BIP143 signing)
├── esplora.rs                 # Esplora API client (mutinynet)
├── msgs/
│   ├── mod.rs                 # Message enum dispatch
│   ├── open_channel2.rs       # Type 64
│   ├── accept_channel2.rs     # Type 65
│   ├── tx_add_input.rs        # Type 66
│   ├── tx_add_output.rs       # Type 67
│   ├── tx_remove_input.rs     # Type 68
│   ├── tx_remove_output.rs    # Type 69
│   ├── tx_complete.rs         # Type 70
│   ├── tx_signatures.rs       # Type 71
│   ├── tx_init_rbf.rs         # Type 72
│   ├── tx_ack_rbf.rs          # Type 73
│   └── tx_abort.rs            # Type 74
└── state_machine/
    ├── mod.rs                 # Direction, TranscriptEntry
    ├── initiator.rs           # InitiatorState + InitiatorSM
    ├── responder.rs           # ResponderState + ResponderSM
    └── session.rs             # DualFundingSession (full negotiation)

fuzz/
├── fuzz_targets/
│   ├── fuzz_message_decode.rs # Fuzz all 11 message decoders
│   └── fuzz_state_machine.rs  # Fuzz state machine transitions
└── corpus/                    # Seed corpus for fuzz targets
```

---

## Running Tests

```bash
# All tests
cargo test

# Specific module
cargo test wire
cargo test state_machine
cargo test msgs

# With output
cargo test -- --nocapture
```

---

## Protocol Flow (BOLT 2)

```
Initiator                              Responder
    |                                      |
    |------- open_channel2 (64) --------->|
    |<------ accept_channel2 (65) --------|
    |                                      |
    |  ← Interactive Transaction Round →   |
    |                                      |
    |---- tx_add_input (66) [serial=0] --->|
    |<--- tx_add_input (66) [serial=1] ----|
    |---- tx_add_output (67) [serial=2] -->|
    |<--- tx_add_output (67) [serial=3] ---|
    |---- tx_complete (70) -------------->|
    |<--- tx_complete (70) ---------------|
    |                                      |
    |  ← Signing (Responder first) →       |
    |                                      |
    |<--- tx_signatures (71) -------------|  ← Responder signs first
    |---- tx_signatures (71) ------------>|
    |                                      |
    ✓  Channel funded! (2-of-2 P2WSH)     |
```

**Key rules enforced:**
- Initiator uses **even** serial IDs (0, 2, 4, …)
- Responder uses **odd** serial IDs (1, 3, 5, …)
- Responder **must sign first**
- Either party can send `tx_abort` at any time

---

## Dependencies

| Crate | Version | Purpose |
|---|---|---|
| `bitcoin` | 0.31 | Transaction building, BIP143 signing |
| `secp256k1` | 0.31 | ECDSA key operations |
| `clap` | 4 | CLI argument parsing |
| `serde` / `serde_json` | 1 | JSON serialization |
| `ureq` | 2.9 | HTTP client (Esplora API) |
| `hex` | 0.4 | Hex encoding |
| `hkdf` | 0.12 | Deterministic key derivation |
| `anyhow` | 1 | Error handling |
| `thiserror` | 1 | Error type derivation |

---

## Context

This repository is the standalone proof-of-knowledge built alongside the Summer of Bitcoin 2026 proposal for the project **"Interactive Transaction (Dual Funding) Fuzzing"**. The actual fellowship deliverable is building a fuzzer inside the [smite](https://github.com/morehouse/smite) repo targeting CLN, Eclair, LDK, and LND's dual funding implementations using AFL++ Nyx mode.

---

## References

- [BOLT 2 — Interactive Transaction Construction](https://github.com/lightning/bolts/blob/master/02-peer-protocol.md#interactive-transaction-construction)
- [smite fuzzing framework](https://github.com/morehouse/smite)
- [Mutinynet Signet Explorer](https://mutinynet.com)
- [Mutinynet Faucet](https://faucet.mutinynet.com)
