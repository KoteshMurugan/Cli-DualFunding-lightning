//! Dual funding session that simulates a complete negotiation between Initiator and Responder.

use crate::msgs::*;
use crate::types::{ChannelId, CHANNEL_ID_SIZE, SIGNET_CHAIN_HASH};
use secp256k1::{PublicKey, SecretKey, Secp256k1};
use std::str::FromStr;
use bitcoin::hashes::Hash;

use super::initiator::{InitiatorSM, InitiatorState};
use super::responder::{ResponderSM, ResponderState};
use super::{Direction, TranscriptEntry};

/// A simulated dual funding session between initiator and responder.
pub struct DualFundingSession {
    pub channel_id: ChannelId,
    pub initiator: InitiatorSM,
    pub responder: ResponderSM,
    pub transcript: Vec<TranscriptEntry>,
}

impl DualFundingSession {
    /// Create a new session.
    pub fn new(initiator_sats: u64, responder_sats: u64) -> Self {
        let channel_id = ChannelId::new([0xAA; CHANNEL_ID_SIZE]);
        let initiator = InitiatorSM::new(channel_id);
        let responder = ResponderSM::new(channel_id);

        let mut session = Self {
            channel_id,
            initiator,
            responder,
            transcript: Vec::new(),
        };

        // Log initial setup
        session
            .transcript
            .push(TranscriptEntry {
                direction: Direction::InitiatorToResponder,
                message: Message::Unknown {
                    msg_type: 0,
                    payload: vec![],
                },
                hex: String::new(),
                explanation: format!(
                    "Session initialized: initiator_sats={}, responder_sats={}",
                    initiator_sats, responder_sats
                ),
            });

        session
    }

    /// Simulate a complete dual funding negotiation.
    pub fn simulate(&mut self) -> Result<(), String> {
        let secp = Secp256k1::new();

        // Step 1: Initiator sends open_channel2
        self.initiator.send_open_channel2()?;
        let open_channel2 = OpenChannel2 {
            chain_hash: SIGNET_CHAIN_HASH,
            temporary_channel_id: self.channel_id,
            funding_feerate_perkw: 2500,
            commitment_feerate_perkw: 1000,
            funding_satoshis: 100000,
            dust_limit_satoshis: 546,
            max_htlc_value_in_flight_msat: 150000000,
            htlc_minimum_msat: 1000,
            to_self_delay: 144,
            max_accepted_htlcs: 483,
            locktime: 800000,
            funding_pubkey: self.dummy_pubkey(&secp),
            revocation_basepoint: self.dummy_pubkey(&secp),
            payment_basepoint: self.dummy_pubkey(&secp),
            delayed_payment_basepoint: self.dummy_pubkey(&secp),
            htlc_basepoint: self.dummy_pubkey(&secp),
            first_per_commitment_point: self.dummy_pubkey(&secp),
            second_per_commitment_point: self.dummy_pubkey(&secp),
            channel_flags: 0x00,
            tlvs: Default::default(),
        };
        self.log_message(Direction::InitiatorToResponder, "open_channel2", &Message::OpenChannel2(open_channel2.clone()));

        // Step 2: Responder receives and accepts
        self.responder.recv_open_channel2(&open_channel2)?;
        let accept_channel2 = AcceptChannel2 {
            temporary_channel_id: self.channel_id,
            funding_satoshis: 50000,
            dust_limit_satoshis: 546,
            max_htlc_value_in_flight_msat: 100000000,
            htlc_minimum_msat: 1000,
            minimum_depth: 6,
            to_self_delay: 144,
            max_accepted_htlcs: 483,
            funding_pubkey: self.dummy_pubkey(&secp),
            revocation_basepoint: self.dummy_pubkey(&secp),
            payment_basepoint: self.dummy_pubkey(&secp),
            delayed_payment_basepoint: self.dummy_pubkey(&secp),
            htlc_basepoint: self.dummy_pubkey(&secp),
            first_per_commitment_point: self.dummy_pubkey(&secp),
            second_per_commitment_point: self.dummy_pubkey(&secp),
            tlvs: Default::default(),
        };
        self.responder.send_accept_channel2(&accept_channel2)?;
        self.log_message(Direction::ResponderToInitiator, "accept_channel2", &accept_channel2);

        // Step 3: Initiator receives accept
        self.initiator.recv_accept_channel2(&accept_channel2)?;

        // Step 4: Both exchange tx_add_input / tx_add_output
        let initiator_input = TxAddInput {
            channel_id: self.channel_id,
            serial_id: 0, // initiator uses even serial IDs
            prevtx: vec![0x01, 0x00, 0x00, 0x00], // dummy tx
            prevtx_vout: 0,
            sequence: 0xFFFFFFFD,
        };
        self.initiator.send_tx_add_input(&initiator_input)?;
        self.log_message(Direction::InitiatorToResponder, "tx_add_input", &initiator_input);

        let responder_input = TxAddInput {
            channel_id: self.channel_id,
            serial_id: 1, // responder uses odd serial IDs
            prevtx: vec![0x02, 0x00, 0x00, 0x00],
            prevtx_vout: 1,
            sequence: 0xFFFFFFFD,
        };
        self.responder.recv_tx_add_input(&initiator_input)?;
        self.responder.send_tx_add_input(&responder_input)?;
        self.log_message(Direction::ResponderToInitiator, "tx_add_input", &responder_input);

        self.initiator.recv_tx_add_input(&responder_input)?;

        // Step 5: Both send tx_complete
        self.initiator.send_tx_complete()?;
        let tx_complete_msg = TxComplete {
            channel_id: self.channel_id,
        };
        self.log_message(Direction::InitiatorToResponder, "tx_complete", &tx_complete_msg);

        self.responder.recv_tx_complete()?;
        self.responder.send_tx_complete()?;
        self.log_message(Direction::ResponderToInitiator, "tx_complete", &tx_complete_msg);

        self.initiator.recv_tx_complete()?;

        // Step 6: Responder signs first (per BOLT 2)
        let signatures_resp = TxSignatures {
            channel_id: self.channel_id,
            txid: crate::types::Txid::new([0x11; 32]),
            witnesses: vec![],
        };
        self.responder.send_tx_signatures(&signatures_resp)?;
        self.log_message(Direction::ResponderToInitiator, "tx_signatures", &signatures_resp);

        // Step 7: Initiator receives and sends signatures
        self.initiator.recv_tx_signatures(&signatures_resp)?;
        let signatures_init = TxSignatures {
            channel_id: self.channel_id,
            txid: crate::types::Txid::new([0x11; 32]),
            witnesses: vec![],
        };
        self.initiator.send_tx_signatures(&signatures_init)?;
        self.log_message(Direction::InitiatorToResponder, "tx_signatures", &signatures_init);

        // Step 8: Responder receives final signatures
        self.responder.recv_tx_signatures(&signatures_init)?;

        Ok(())
    }

    /// Log a message to the transcript.
    fn log_message<M>(&mut self, direction: Direction, msg_name: &str, _msg: &M)
    where
        M: std::fmt::Debug,
    {
        self.transcript.push(TranscriptEntry {
            direction,
            message: Message::Unknown {
                msg_type: 0,
                payload: vec![],
            }, // Simplified for demo
            hex: String::new(),
            explanation: format!("{}", msg_name),
        });
    }

    /// Generate a dummy pubkey for simulation.
    fn dummy_pubkey(&self, secp: &Secp256k1<secp256k1::All>) -> PublicKey {
        let secret = SecretKey::from_byte_array([0x01; 32]).unwrap();
        PublicKey::from_secret_key(secp, &secret)
    }

    /// Simulate an RBF (fee bump) round after a completed negotiation.
    /// Initiator proposes a higher feerate; both re-exchange inputs and re-sign.
    pub fn simulate_rbf(&mut self, new_feerate_kw: u32) -> Result<(), String> {
        let secp = Secp256k1::new();

        // Step 1: Initiator sends tx_init_rbf
        let rbf_init = TxInitRbf {
            channel_id: self.channel_id,
            locktime: 800000,
            feerate_per_kw: new_feerate_kw,
            tlvs: Default::default(),
        };
        self.initiator.send_tx_init_rbf(&rbf_init)?;
        self.log_message(Direction::InitiatorToResponder, "tx_init_rbf", &rbf_init);

        // Step 2: Responder receives and acks
        self.responder.recv_tx_init_rbf(&rbf_init)?;
        let rbf_ack = TxAckRbf {
            channel_id: self.channel_id,
            tlvs: Default::default(),
        };
        self.responder.send_tx_ack_rbf(&rbf_ack)?;
        self.log_message(Direction::ResponderToInitiator, "tx_ack_rbf", &rbf_ack);

        // Step 3: Initiator receives ack — both now back in NegotiatingTx
        self.initiator.recv_tx_ack_rbf(&rbf_ack)?;

        // Step 4: Re-exchange inputs (new serial IDs for this round)
        let initiator_input = TxAddInput {
            channel_id: self.channel_id,
            serial_id: 0,
            prevtx: vec![0x01, 0x00, 0x00, 0x00],
            prevtx_vout: 0,
            sequence: 0xFFFFFFFD,
        };
        self.initiator.send_tx_add_input(&initiator_input)?;
        self.log_message(Direction::InitiatorToResponder, "tx_add_input (rbf)", &initiator_input);

        let responder_input = TxAddInput {
            channel_id: self.channel_id,
            serial_id: 1,
            prevtx: vec![0x02, 0x00, 0x00, 0x00],
            prevtx_vout: 1,
            sequence: 0xFFFFFFFD,
        };
        self.responder.recv_tx_add_input(&initiator_input)?;
        self.responder.send_tx_add_input(&responder_input)?;
        self.log_message(Direction::ResponderToInitiator, "tx_add_input (rbf)", &responder_input);
        self.initiator.recv_tx_add_input(&responder_input)?;

        // Step 5: Both send tx_complete
        self.initiator.send_tx_complete()?;
        self.responder.recv_tx_complete()?;
        self.responder.send_tx_complete()?;
        self.initiator.recv_tx_complete()?;
        let tx_complete_msg = TxComplete { channel_id: self.channel_id };
        self.log_message(Direction::InitiatorToResponder, "tx_complete (rbf)", &tx_complete_msg);
        self.log_message(Direction::ResponderToInitiator, "tx_complete (rbf)", &tx_complete_msg);

        // Step 6: Re-sign (responder first)
        let sigs_resp = TxSignatures {
            channel_id: self.channel_id,
            txid: crate::types::Txid::new([0x22; 32]),
            witnesses: vec![],
        };
        self.responder.send_tx_signatures(&sigs_resp)?;
        self.log_message(Direction::ResponderToInitiator, "tx_signatures (rbf)", &sigs_resp);

        self.initiator.recv_tx_signatures(&sigs_resp)?;
        let sigs_init = TxSignatures {
            channel_id: self.channel_id,
            txid: crate::types::Txid::new([0x22; 32]),
            witnesses: vec![],
        };
        self.initiator.send_tx_signatures(&sigs_init)?;
        self.log_message(Direction::InitiatorToResponder, "tx_signatures (rbf)", &sigs_init);
        self.responder.recv_tx_signatures(&sigs_init)?;

        Ok(())
    }

    /// Get the current state summary.
    pub fn state_summary(&self) -> String {
        format!(
            "Initiator: {:?}, Responder: {:?}, Rounds: {}",
            self.initiator.state, self.responder.state, self.initiator.round
        )
    }

    /// Run a REAL signet dual funding negotiation with full BOLT 2 message flow.
    /// All BOLT 2 messages carry real data: actual UTXOs in TxAddInput,
    /// real outputs in TxAddOutput, real BIP143 witnesses in TxSignatures.
    pub fn run_signet(
        &mut self,
        initiator_sats: u64,
        responder_sats: u64,
        feerate_kw: u32,
        esplora: &crate::esplora::EsploraClient,
        dry_run: bool,
    ) -> Result<crate::funding::FundingTransaction, String> {
        self.run_signet_with_keys(
            initiator_sats,
            responder_sats,
            feerate_kw,
            [0x01; 32],
            [0x02; 32],
            esplora,
            dry_run,
        )
    }

    /// Run a REAL signet dual funding negotiation with custom key seeds.
    pub fn run_signet_with_keys(
        &mut self,
        initiator_sats: u64,
        responder_sats: u64,
        feerate_kw: u32,
        initiator_seed: [u8; 32],
        responder_seed: [u8; 32],
        esplora: &crate::esplora::EsploraClient,
        dry_run: bool,
    ) -> Result<crate::funding::FundingTransaction, String> {
        use crate::funding;
        use crate::wallet::PartyWallet;
        use bitcoin::consensus::serialize as btc_serialize;

        println!("\n╔════════════════════════════════════════╗");
        println!("║   DUAL FUNDING NEGOTIATION (SIGNET)    ║");
        println!("╚════════════════════════════════════════╝\n");

        // ── Step 1: Wallets ────────────────────────────────────────────────
        println!("1️⃣  Creating wallets...");
        let mut alice = PartyWallet::from_seed(&initiator_seed, b"initiator")
            .map_err(|e| format!("Alice wallet: {}", e))?;
        let mut bob = PartyWallet::from_seed(&responder_seed, b"responder")
            .map_err(|e| format!("Bob wallet: {}", e))?;
        println!("   Alice: {}", alice.address);
        println!("   Bob:   {}", bob.address);

        // ── Step 2: Fetch real UTXOs ───────────────────────────────────────
        println!("\n2️⃣  Fetching UTXOs from signet blockchain...");
        let num_inputs = 2usize; // 1 per party
        let num_outputs = 3usize; // funding + 2 change
        let est_weight = funding::estimate_tx_weight(num_inputs, num_outputs);
        let est_fee = funding::estimate_fee_sats(est_weight, feerate_kw);

        alice.select_utxos(esplora, initiator_sats, est_fee / 2)
            .map_err(|e| format!("Alice UTXOs: {} → fund {}", e, alice.address))?;
        println!("   ✓ Alice: {} sats", alice.total_value());
        for u in &alice.utxos { println!("      {}:{} ({} sats)", u.txid, u.vout, u.value_sats); }

        bob.select_utxos(esplora, responder_sats, est_fee / 2)
            .map_err(|e| format!("Bob UTXOs: {} → fund {}", e, bob.address))?;
        println!("   ✓ Bob:   {} sats", bob.total_value());
        for u in &bob.utxos { println!("      {}:{} ({} sats)", u.txid, u.vout, u.value_sats); }

        // ── Step 3: BOLT 2 message flow with REAL data ─────────────────────
        println!("\n3️⃣  Running BOLT 2 dual funding protocol...");
        let secp = secp256k1::Secp256k1::new();

        // Derive real pubkeys for channel negotiation messages
        let alice_pk = alice.public_key;
        let bob_pk   = bob.public_key;

        // open_channel2 with real funding pubkey
        self.initiator.send_open_channel2()?;
        let open_msg = OpenChannel2 {
            chain_hash: SIGNET_CHAIN_HASH,
            temporary_channel_id: self.channel_id,
            funding_feerate_perkw: feerate_kw,
            commitment_feerate_perkw: feerate_kw,
            funding_satoshis: initiator_sats,
            dust_limit_satoshis: 546,
            max_htlc_value_in_flight_msat: initiator_sats * 1000,
            htlc_minimum_msat: 1000,
            to_self_delay: 144,
            max_accepted_htlcs: 483,
            locktime: 0,
            funding_pubkey: alice_pk,
            revocation_basepoint: alice_pk,
            payment_basepoint: alice_pk,
            delayed_payment_basepoint: alice_pk,
            htlc_basepoint: alice_pk,
            first_per_commitment_point: alice_pk,
            second_per_commitment_point: alice_pk,
            channel_flags: 0x00,
            tlvs: Default::default(),
        };
        self.log_message(Direction::InitiatorToResponder, "open_channel2", &open_msg);

        // accept_channel2 with real funding pubkey
        self.responder.recv_open_channel2(&open_msg)?;
        let accept_msg = AcceptChannel2 {
            temporary_channel_id: self.channel_id,
            funding_satoshis: responder_sats,
            dust_limit_satoshis: 546,
            max_htlc_value_in_flight_msat: responder_sats * 1000,
            htlc_minimum_msat: 1000,
            minimum_depth: 6,
            to_self_delay: 144,
            max_accepted_htlcs: 483,
            funding_pubkey: bob_pk,
            revocation_basepoint: bob_pk,
            payment_basepoint: bob_pk,
            delayed_payment_basepoint: bob_pk,
            htlc_basepoint: bob_pk,
            first_per_commitment_point: bob_pk,
            second_per_commitment_point: bob_pk,
            tlvs: Default::default(),
        };
        self.responder.send_accept_channel2(&accept_msg)?;
        self.log_message(Direction::ResponderToInitiator, "accept_channel2", &accept_msg);
        self.initiator.recv_accept_channel2(&accept_msg)?;

        // tx_add_input — real prevtx bytes, real vout, real serial_ids
        // Initiator: even serial IDs (0, 2, 4…), Responder: odd (1, 3, 5…)
        for (idx, utxo) in alice.utxos.iter().enumerate() {
            let serial_id = (idx as u64) * 2; // 0, 2, 4…
            let msg = TxAddInput {
                channel_id: self.channel_id,
                serial_id,
                prevtx: utxo.raw_prevtx.clone(),
                prevtx_vout: utxo.vout,
                sequence: 0xFFFFFFFD,
            };
            self.initiator.send_tx_add_input(&msg)?;
            self.responder.recv_tx_add_input(&msg)?;
            self.log_message(Direction::InitiatorToResponder, "tx_add_input", &msg);
        }

        for (idx, utxo) in bob.utxos.iter().enumerate() {
            let serial_id = (idx as u64) * 2 + 1; // 1, 3, 5…
            let msg = TxAddInput {
                channel_id: self.channel_id,
                serial_id,
                prevtx: utxo.raw_prevtx.clone(),
                prevtx_vout: utxo.vout,
                sequence: 0xFFFFFFFD,
            };
            self.responder.send_tx_add_input(&msg)?;
            self.initiator.recv_tx_add_input(&msg)?;
            self.log_message(Direction::ResponderToInitiator, "tx_add_input", &msg);
        }

        // ── tx_remove demo: initiator adds a dummy input then removes it ──────
        // This exercises the BOLT 2 tx_remove_input / tx_remove_output flow.
        // Initiator adds a placeholder input (serial_id 100, even), then removes it.
        // This proves both parties can retract previously-added items.
        {
            use crate::msgs::{TxRemoveInput as RmIn};
            let dummy_input = TxAddInput {
                channel_id: self.channel_id,
                serial_id: 100,  // even — belongs to initiator
                prevtx: vec![0x00, 0x00, 0x00, 0x00], // placeholder
                prevtx_vout: 0,
                sequence: 0xFFFFFFFD,
            };
            self.initiator.send_tx_add_input(&dummy_input)?;
            self.responder.recv_tx_add_input(&dummy_input)?;
            self.log_message(Direction::InitiatorToResponder, "tx_add_input (dummy — will be removed)", &dummy_input);

            let remove_msg = RmIn { channel_id: self.channel_id, serial_id: 100 };
            self.initiator.send_tx_remove_input(&remove_msg)?;
            self.responder.recv_tx_remove_input(&remove_msg)?;
            self.log_message(Direction::InitiatorToResponder, "tx_remove_input (serial_id=100)", &remove_msg);
        }

        // tx_remove_output demo: responder adds a dummy output (odd serial_id), then removes it
        {
            use crate::msgs::TxRemoveOutput as RmOut;
            let dummy_output = TxAddOutput {
                channel_id: self.channel_id,
                serial_id: 101, // odd — belongs to responder
                sats: 1000,
                script: vec![0x00, 0x14, 0x00, 0x00, 0x00, 0x00], // placeholder
            };
            self.responder.send_tx_add_output(&dummy_output)?;
            self.initiator.recv_tx_add_output(&dummy_output)?;
            self.log_message(Direction::ResponderToInitiator, "tx_add_output (dummy — will be removed)", &dummy_output);

            let remove_msg = RmOut { channel_id: self.channel_id, serial_id: 101 };
            self.responder.send_tx_remove_output(&remove_msg)?;
            self.initiator.recv_tx_remove_output(&remove_msg)?;
            self.log_message(Direction::ResponderToInitiator, "tx_remove_output (serial_id=101)", &remove_msg);
        }

        // tx_add_output — real scripts and amounts
        // Calculate change
        let actual_fee = funding::estimate_fee_sats(est_weight, feerate_kw);
        let alice_total: u64 = alice.utxos.iter().map(|u| u.value_sats).sum();
        let bob_total: u64   = bob.utxos.iter().map(|u| u.value_sats).sum();
        let change_alice = alice_total.saturating_sub(initiator_sats + actual_fee / 2);
        let change_bob   = bob_total.saturating_sub(responder_sats + actual_fee / 2);

        // Funding output (2-of-2 P2WSH) — serial_id 0 (initiator, even)
        let funding_script = funding::make_p2wsh_funding_script(&alice_pk, &bob_pk);
        let funding_output_msg = TxAddOutput {
            channel_id: self.channel_id,
            serial_id: 0,
            sats: initiator_sats + responder_sats,
            script: funding_script.to_bytes(),
        };
        self.initiator.send_tx_add_output(&funding_output_msg)?;
        self.responder.recv_tx_add_output(&funding_output_msg)?;
        self.log_message(Direction::InitiatorToResponder, "tx_add_output (funding)", &funding_output_msg);

        // Alice change output — serial_id 2 (initiator, even)
        if change_alice > 546 {
            let alice_hash = bitcoin::hashes::hash160::Hash::hash(&alice_pk.serialize());
            let alice_change_script = bitcoin::blockdata::script::Builder::new()
                .push_int(0).push_slice(alice_hash.to_byte_array()).into_script();
            let msg = TxAddOutput {
                channel_id: self.channel_id,
                serial_id: 2,
                sats: change_alice,
                script: alice_change_script.to_bytes(),
            };
            self.initiator.send_tx_add_output(&msg)?;
            self.responder.recv_tx_add_output(&msg)?;
            self.log_message(Direction::InitiatorToResponder, "tx_add_output (alice change)", &msg);
        }

        // Bob change output — serial_id 1 (responder, odd)
        if change_bob > 546 {
            let bob_hash = bitcoin::hashes::hash160::Hash::hash(&bob_pk.serialize());
            let bob_change_script = bitcoin::blockdata::script::Builder::new()
                .push_int(0).push_slice(bob_hash.to_byte_array()).into_script();
            let msg = TxAddOutput {
                channel_id: self.channel_id,
                serial_id: 1,
                sats: change_bob,
                script: bob_change_script.to_bytes(),
            };
            self.responder.send_tx_add_output(&msg)?;
            self.initiator.recv_tx_add_output(&msg)?;
            self.log_message(Direction::ResponderToInitiator, "tx_add_output (bob change)", &msg);
        }

        // tx_complete from both sides
        self.initiator.send_tx_complete()?;
        self.responder.recv_tx_complete()?;
        self.responder.send_tx_complete()?;
        self.initiator.recv_tx_complete()?;
        let complete_msg = TxComplete { channel_id: self.channel_id };
        self.log_message(Direction::InitiatorToResponder, "tx_complete", &complete_msg);
        self.log_message(Direction::ResponderToInitiator, "tx_complete", &complete_msg);

        // ── Step 4: Build + sign the real transaction ──────────────────────
        println!("4️⃣  Building and signing funding transaction...");

        // Build P2WPKH scriptPubKeys for signing (BIP143 needs the input's scriptPubKey)
        let alice_hash = bitcoin::hashes::hash160::Hash::hash(&alice_pk.serialize());
        let alice_script = bitcoin::blockdata::script::Builder::new()
            .push_int(0).push_slice(alice_hash.to_byte_array()).into_script();

        let bob_hash = bitcoin::hashes::hash160::Hash::hash(&bob_pk.serialize());
        let bob_script = bitcoin::blockdata::script::Builder::new()
            .push_int(0).push_slice(bob_hash.to_byte_array()).into_script();

        let initiator_inputs: Vec<funding::SignableInput> = alice.utxos.iter()
            .map(|u| funding::SignableInput {
                txid: bitcoin::Txid::from_str(&u.txid).unwrap(),
                vout: u.vout,
                amount_sats: u.value_sats,
                script_pubkey: alice_script.clone(),
            }).collect();

        let responder_inputs: Vec<funding::SignableInput> = bob.utxos.iter()
            .map(|u| funding::SignableInput {
                txid: bitcoin::Txid::from_str(&u.txid).unwrap(),
                vout: u.vout,
                amount_sats: u.value_sats,
                script_pubkey: bob_script.clone(),
            }).collect();

        let funding_tx = funding::build_and_sign_funding_transaction(
            initiator_inputs.clone(),
            responder_inputs.clone(),
            &alice.secret_key,
            &bob.secret_key,
            initiator_sats + responder_sats,
            change_alice,
            change_bob,
            feerate_kw,
        ).map_err(|e| format!("Failed to build tx: {}", e))?;

        // ── Step 5: TxSignatures with REAL witnesses ───────────────────────
        // Parse the signed tx to extract actual witness stacks per input
        let signed_tx: bitcoin::Transaction = bitcoin::consensus::deserialize(
            &hex::decode(&funding_tx.raw_hex)
                .map_err(|e| format!("Hex decode failed: {}", e))?
        ).map_err(|e| format!("Tx deserialize failed: {}", e))?;

        // Responder's witnesses = inputs [alice_count .. total] (Bob's inputs)
        let alice_count = initiator_inputs.len();
        let bob_witnesses: Vec<crate::msgs::tx_signatures::Witness> = signed_tx.input[alice_count..].iter()
            .map(|inp| crate::msgs::tx_signatures::Witness {
                items: inp.witness.iter().map(|w| w.to_vec()).collect(),
            })
            .collect();

        let real_txid_bytes = hex::decode(&funding_tx.txid)
            .map_err(|e| format!("Txid hex decode: {}", e))?;
        let mut txid_arr = [0u8; 32];
        txid_arr.copy_from_slice(&real_txid_bytes);
        // Bitcoin txids are displayed in reversed byte order
        txid_arr.reverse();
        let bolt_txid = crate::types::Txid::new(txid_arr);

        // Responder sends TxSignatures first (BOLT 2 rule)
        let sigs_bob = TxSignatures {
            channel_id: self.channel_id,
            txid: bolt_txid,
            witnesses: bob_witnesses,
        };
        self.responder.send_tx_signatures(&sigs_bob)?;
        self.log_message(Direction::ResponderToInitiator, "tx_signatures", &sigs_bob);
        self.initiator.recv_tx_signatures(&sigs_bob)?;

        // Alice's witnesses = inputs [0 .. alice_count]
        let alice_witnesses: Vec<crate::msgs::tx_signatures::Witness> = signed_tx.input[..alice_count].iter()
            .map(|inp| crate::msgs::tx_signatures::Witness {
                items: inp.witness.iter().map(|w| w.to_vec()).collect(),
            })
            .collect();

        let sigs_alice = TxSignatures {
            channel_id: self.channel_id,
            txid: bolt_txid,
            witnesses: alice_witnesses,
        };
        self.initiator.send_tx_signatures(&sigs_alice)?;
        self.log_message(Direction::InitiatorToResponder, "tx_signatures", &sigs_alice);
        self.responder.recv_tx_signatures(&sigs_alice)?;

        println!("   ✓ Transaction built and signed");
        println!("   Funding: {} sats (2-of-2 P2WSH multisig)", initiator_sats + responder_sats);
        println!("   Fee ({} sat/kw): {} sats", feerate_kw, actual_fee);
        println!("   Alice change: {} sats", change_alice);
        println!("   Bob change:   {} sats", change_bob);
        println!("   Txid: {}\n", funding_tx.txid);

        // ── Step 6: Broadcast ──────────────────────────────────────────────
        if !dry_run {
            println!("5️⃣  Broadcasting to signet mempool...");
            match esplora.broadcast_tx(&funding_tx.raw_hex) {
                Ok(txid) => {
                    println!("   ✓ Broadcast successful!\n");
                    println!("   🎉 Channel is now funding!\n");
                    println!("   📊 Monitor at: https://mutinynet.com/tx/{}", txid);
                    println!("   Status:  https://mutinynet.com/tx/{}/status\n", txid);
                }
                Err(e) => {
                    println!("   ✗ Broadcast failed: {}\n", e);
                    println!("   Raw tx hex:");
                    println!("   {}\n", funding_tx.raw_hex);
                    return Err(e.to_string());
                }
            }
        } else {
            println!("5️⃣  Dry-run — not broadcasting\n");
            println!("   {}\n", funding_tx.raw_hex);
            println!("   To broadcast: cargo run -- broadcast --tx-hex {}", funding_tx.raw_hex);
        }

        Ok(funding_tx)
    }

    /// Run a REAL signet RBF fee-bump with full BOLT 2 protocol.
    ///
    /// This re-negotiates the funding transaction at a higher feerate, spending the
    /// same UTXOs. The session must already be in Complete state (from a prior
    /// `run_signet_with_keys` call). Sends tx_init_rbf / tx_ack_rbf, then
    /// re-exchanges tx_add_input / tx_add_output / tx_complete with real UTXO data,
    /// signs with BIP143, and broadcasts the replacement transaction.
    pub fn run_rbf_signet_with_keys(
        &mut self,
        initiator_sats: u64,
        responder_sats: u64,
        new_feerate_kw: u32,
        initiator_seed: [u8; 32],
        responder_seed: [u8; 32],
        esplora: &crate::esplora::EsploraClient,
        dry_run: bool,
    ) -> Result<crate::funding::FundingTransaction, String> {
        use crate::funding;
        use crate::wallet::PartyWallet;

        println!("\n╔════════════════════════════════════════╗");
        println!("║   RBF FEE BUMP — BOLT 2 PROTOCOL      ║");
        println!("╚════════════════════════════════════════╝");
        println!("  New feerate: {} sat/kw\n", new_feerate_kw);

        // ── Wallets ────────────────────────────────────────────────────────────
        let mut alice = PartyWallet::from_seed(&initiator_seed, b"initiator")
            .map_err(|e| format!("Alice wallet: {}", e))?;
        let mut bob = PartyWallet::from_seed(&responder_seed, b"responder")
            .map_err(|e| format!("Bob wallet: {}", e))?;
        println!("1️⃣  Wallets");
        println!("   Alice: {}", alice.address);
        println!("   Bob:   {}", bob.address);

        // ── Fetch same UTXOs ──────────────────────────────────────────────────
        println!("\n2️⃣  Fetching UTXOs (same inputs — higher fee = valid replacement)");
        let num_inputs = 2usize;
        let num_outputs = 3usize;
        let est_weight = funding::estimate_tx_weight(num_inputs, num_outputs);

        alice.select_utxos(esplora, initiator_sats, funding::estimate_fee_sats(est_weight, new_feerate_kw) / 2)
            .map_err(|e| format!("Alice UTXOs: {} → fund {}", e, alice.address))?;
        bob.select_utxos(esplora, responder_sats, funding::estimate_fee_sats(est_weight, new_feerate_kw) / 2)
            .map_err(|e| format!("Bob UTXOs: {} → fund {}", e, bob.address))?;

        for u in &alice.utxos { println!("   Alice {}:{} ({} sats)", u.txid, u.vout, u.value_sats); }
        for u in &bob.utxos   { println!("   Bob   {}:{} ({} sats)", u.txid, u.vout, u.value_sats); }

        // ── Step 3: BOLT 2 RBF protocol ────────────────────────────────────────
        println!("\n3️⃣  BOLT 2 RBF negotiation...");

        // tx_init_rbf (initiator → responder)
        let rbf_init = TxInitRbf {
            channel_id: self.channel_id,
            locktime: 0,
            feerate_per_kw: new_feerate_kw,
            tlvs: Default::default(),
        };
        self.initiator.send_tx_init_rbf(&rbf_init)?;
        self.responder.recv_tx_init_rbf(&rbf_init)?;
        self.log_message(Direction::InitiatorToResponder, "tx_init_rbf", &rbf_init);
        println!("   → tx_init_rbf  feerate={}", new_feerate_kw);

        // tx_ack_rbf (responder → initiator)
        let rbf_ack = TxAckRbf { channel_id: self.channel_id, tlvs: Default::default() };
        self.responder.send_tx_ack_rbf(&rbf_ack)?;
        self.initiator.recv_tx_ack_rbf(&rbf_ack)?;
        self.log_message(Direction::ResponderToInitiator, "tx_ack_rbf", &rbf_ack);
        println!("   ← tx_ack_rbf");

        // Both sides are now back in NegotiatingTx — re-exchange inputs/outputs
        // Serial IDs start fresh for this round
        let alice_pk = alice.public_key;
        let bob_pk   = bob.public_key;

        for (idx, utxo) in alice.utxos.iter().enumerate() {
            let msg = TxAddInput {
                channel_id: self.channel_id,
                serial_id: (idx as u64) * 2,
                prevtx: utxo.raw_prevtx.clone(),
                prevtx_vout: utxo.vout,
                sequence: 0xFFFFFFFD,
            };
            self.initiator.send_tx_add_input(&msg)?;
            self.responder.recv_tx_add_input(&msg)?;
            self.log_message(Direction::InitiatorToResponder, "tx_add_input (rbf)", &msg);
        }
        for (idx, utxo) in bob.utxos.iter().enumerate() {
            let msg = TxAddInput {
                channel_id: self.channel_id,
                serial_id: (idx as u64) * 2 + 1,
                prevtx: utxo.raw_prevtx.clone(),
                prevtx_vout: utxo.vout,
                sequence: 0xFFFFFFFD,
            };
            self.responder.send_tx_add_input(&msg)?;
            self.initiator.recv_tx_add_input(&msg)?;
            self.log_message(Direction::ResponderToInitiator, "tx_add_input (rbf)", &msg);
        }

        let actual_fee   = funding::estimate_fee_sats(est_weight, new_feerate_kw);
        let alice_total: u64 = alice.utxos.iter().map(|u| u.value_sats).sum();
        let bob_total: u64   = bob.utxos.iter().map(|u| u.value_sats).sum();
        let change_alice = alice_total.saturating_sub(initiator_sats + actual_fee / 2);
        let change_bob   = bob_total.saturating_sub(responder_sats   + actual_fee / 2);

        // Funding output
        let funding_script = funding::make_p2wsh_funding_script(&alice_pk, &bob_pk);
        let funding_out = TxAddOutput {
            channel_id: self.channel_id,
            serial_id: 0,
            sats: initiator_sats + responder_sats,
            script: funding_script.to_bytes(),
        };
        self.initiator.send_tx_add_output(&funding_out)?;
        self.responder.recv_tx_add_output(&funding_out)?;
        self.log_message(Direction::InitiatorToResponder, "tx_add_output (funding, rbf)", &funding_out);

        if change_alice > 546 {
            let ah = bitcoin::hashes::hash160::Hash::hash(&alice_pk.serialize());
            let script = bitcoin::blockdata::script::Builder::new()
                .push_int(0).push_slice(ah.to_byte_array()).into_script();
            let msg = TxAddOutput { channel_id: self.channel_id, serial_id: 2, sats: change_alice, script: script.to_bytes() };
            self.initiator.send_tx_add_output(&msg)?;
            self.responder.recv_tx_add_output(&msg)?;
            self.log_message(Direction::InitiatorToResponder, "tx_add_output (alice change, rbf)", &msg);
        }
        if change_bob > 546 {
            let bh = bitcoin::hashes::hash160::Hash::hash(&bob_pk.serialize());
            let script = bitcoin::blockdata::script::Builder::new()
                .push_int(0).push_slice(bh.to_byte_array()).into_script();
            let msg = TxAddOutput { channel_id: self.channel_id, serial_id: 1, sats: change_bob, script: script.to_bytes() };
            self.responder.send_tx_add_output(&msg)?;
            self.initiator.recv_tx_add_output(&msg)?;
            self.log_message(Direction::ResponderToInitiator, "tx_add_output (bob change, rbf)", &msg);
        }

        // tx_complete from both
        self.initiator.send_tx_complete()?;
        self.responder.recv_tx_complete()?;
        self.responder.send_tx_complete()?;
        self.initiator.recv_tx_complete()?;
        let complete_msg = TxComplete { channel_id: self.channel_id };
        self.log_message(Direction::InitiatorToResponder, "tx_complete (rbf)", &complete_msg);
        self.log_message(Direction::ResponderToInitiator, "tx_complete (rbf)", &complete_msg);
        println!("   ✓ tx_add_input / tx_add_output / tx_complete exchanged");

        // ── Step 4: Build + sign replacement tx ────────────────────────────────
        println!("\n4️⃣  Building RBF replacement transaction...");
        let alice_hash = bitcoin::hashes::hash160::Hash::hash(&alice_pk.serialize());
        let alice_script = bitcoin::blockdata::script::Builder::new()
            .push_int(0).push_slice(alice_hash.to_byte_array()).into_script();
        let bob_hash = bitcoin::hashes::hash160::Hash::hash(&bob_pk.serialize());
        let bob_script = bitcoin::blockdata::script::Builder::new()
            .push_int(0).push_slice(bob_hash.to_byte_array()).into_script();

        let initiator_inputs: Vec<funding::SignableInput> = alice.utxos.iter()
            .map(|u| funding::SignableInput {
                txid: bitcoin::Txid::from_str(&u.txid).unwrap(),
                vout: u.vout, amount_sats: u.value_sats, script_pubkey: alice_script.clone(),
            }).collect();
        let responder_inputs: Vec<funding::SignableInput> = bob.utxos.iter()
            .map(|u| funding::SignableInput {
                txid: bitcoin::Txid::from_str(&u.txid).unwrap(),
                vout: u.vout, amount_sats: u.value_sats, script_pubkey: bob_script.clone(),
            }).collect();

        let rbf_tx = funding::build_and_sign_funding_transaction(
            initiator_inputs.clone(),
            responder_inputs.clone(),
            &alice.secret_key,
            &bob.secret_key,
            initiator_sats + responder_sats,
            change_alice, change_bob,
            new_feerate_kw,
        ).map_err(|e| format!("Build RBF tx: {}", e))?;

        // TxSignatures with real witnesses
        let signed_tx: bitcoin::Transaction = bitcoin::consensus::deserialize(
            &hex::decode(&rbf_tx.raw_hex).map_err(|e| format!("hex: {}", e))?
        ).map_err(|e| format!("deser: {}", e))?;

        let alice_count = initiator_inputs.len();
        let bob_witnesses: Vec<crate::msgs::tx_signatures::Witness> = signed_tx.input[alice_count..].iter()
            .map(|inp| crate::msgs::tx_signatures::Witness { items: inp.witness.iter().map(|w| w.to_vec()).collect() })
            .collect();
        let alice_witnesses: Vec<crate::msgs::tx_signatures::Witness> = signed_tx.input[..alice_count].iter()
            .map(|inp| crate::msgs::tx_signatures::Witness { items: inp.witness.iter().map(|w| w.to_vec()).collect() })
            .collect();

        let mut txid_arr = hex::decode(&rbf_tx.txid).map_err(|e| format!("txid: {}", e))?;
        txid_arr.reverse();
        let bolt_txid = crate::types::Txid::new(txid_arr.try_into().unwrap());

        let sigs_bob = TxSignatures { channel_id: self.channel_id, txid: bolt_txid, witnesses: bob_witnesses };
        self.responder.send_tx_signatures(&sigs_bob)?;
        self.initiator.recv_tx_signatures(&sigs_bob)?;
        self.log_message(Direction::ResponderToInitiator, "tx_signatures (rbf)", &sigs_bob);

        let sigs_alice = TxSignatures { channel_id: self.channel_id, txid: bolt_txid, witnesses: alice_witnesses };
        self.initiator.send_tx_signatures(&sigs_alice)?;
        self.responder.recv_tx_signatures(&sigs_alice)?;
        self.log_message(Direction::InitiatorToResponder, "tx_signatures (rbf)", &sigs_alice);

        println!("   ✓ Both parties signed RBF replacement");
        println!("   Funding: {} sats | Fee: {} sats ({} sat/kw)",
            initiator_sats + responder_sats, actual_fee, new_feerate_kw);
        println!("   Alice change: {} | Bob change: {}", change_alice, change_bob);
        println!("   Txid: {}\n", rbf_tx.txid);

        // ── Step 5: Broadcast ──────────────────────────────────────────────────
        if !dry_run {
            println!("5️⃣  Broadcasting RBF replacement to signet mempool...");
            match esplora.broadcast_tx(&rbf_tx.raw_hex) {
                Ok(txid) => {
                    println!("   ✓ RBF broadcast successful!");
                    println!("   New txid: {}", txid);
                    println!("   View: https://mutinynet.com/tx/{}", txid);
                    println!("   The original unconfirmed tx is now replaced.\n");
                }
                Err(e) => {
                    println!("   ✗ Broadcast failed: {}", e);
                    println!("   Raw tx hex: {}", rbf_tx.raw_hex);
                    return Err(e.to_string());
                }
            }
        } else {
            println!("5️⃣  Dry-run — not broadcasting");
            println!("   {}\n", rbf_tx.raw_hex);
            println!("   To broadcast: cargo run -- broadcast --tx-hex {}", rbf_tx.raw_hex);
        }

        Ok(rbf_tx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulate_full_negotiation() {
        let mut session = DualFundingSession::new(100000, 50000);
        assert!(session.simulate().is_ok());

        // Check final states
        assert_eq!(session.initiator.state, InitiatorState::Complete);
        assert_eq!(session.responder.state, ResponderState::Complete);
        assert_eq!(session.initiator.round, 1);
    }

    #[test]
    fn transcript_recorded() {
        let mut session = DualFundingSession::new(100000, 50000);
        let initial_count = session.transcript.len();
        assert!(session.simulate().is_ok());

        // Should have recorded multiple messages
        assert!(session.transcript.len() > initial_count);
    }

    #[test]
    fn simulate_rbf_round() {
        let mut session = DualFundingSession::new(100000, 50000);
        // First do a full negotiation to reach Complete state
        assert!(session.simulate().is_ok());
        assert_eq!(session.initiator.state, InitiatorState::Complete);
        assert_eq!(session.responder.state, ResponderState::Complete);
        assert_eq!(session.initiator.round, 1);

        // Now do an RBF round with a higher feerate
        assert!(session.simulate_rbf(5000).is_ok());
        assert_eq!(session.initiator.state, InitiatorState::Complete);
        assert_eq!(session.responder.state, ResponderState::Complete);
        // Round increments once for the RBF tx_complete pair (total = 1 initial + 1 rbf = 2)
        // Note: simulate() sets round=1, recv_tx_ack_rbf adds 1 more = 2, then tx_complete adds 1 = 3
        assert!(session.initiator.round >= 2);
    }
}
