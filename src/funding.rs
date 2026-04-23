//! Real Bitcoin transaction construction with ECDSA signing.

use anyhow::{anyhow, Result};
use bitcoin::{
    Transaction, TxIn, TxOut, OutPoint, Sequence, Witness,
    hashes::Hash,
    ScriptBuf, Amount, Txid,
    consensus::encode::serialize_hex,
};
use secp256k1::{Secp256k1, SecretKey, Message};
use std::str::FromStr;

/// Result of a funding transaction
#[derive(Debug, Clone)]
pub struct FundingTransaction {
    pub txid: String,
    pub raw_hex: String,
}

/// Input data for signing
#[derive(Clone)]
pub struct SignableInput {
    pub txid: Txid,
    pub vout: u32,
    pub amount_sats: u64,
    pub script_pubkey: ScriptBuf,
}

/// Build a P2WSH 2-of-2 multisig funding script (BOLT 3).
/// Pubkeys are sorted lexicographically (33-byte compressed) before building the redeem script.
/// Redeem script: OP_2 <min_key> <max_key> OP_2 OP_CHECKMULTISIG
/// Output script:  OP_0 <SHA256(redeem_script)>
pub fn make_p2wsh_funding_script(
    pubkey_a: &secp256k1::PublicKey,
    pubkey_b: &secp256k1::PublicKey,
) -> ScriptBuf {
    let a = pubkey_a.serialize();
    let b = pubkey_b.serialize();

    // BOLT 3: lexicographic sort so both parties derive the same script
    let (min_key, max_key) = if a <= b { (a, b) } else { (b, a) };

    // Redeem script: OP_2 <33-byte key> <33-byte key> OP_2 OP_CHECKMULTISIG
    let redeem_script = bitcoin::blockdata::script::Builder::new()
        .push_int(2)
        .push_slice(min_key)
        .push_slice(max_key)
        .push_int(2)
        .push_opcode(bitcoin::blockdata::opcodes::all::OP_CHECKMULTISIG)
        .into_script();

    // P2WSH: OP_0 <SHA256(redeem_script)>
    let redeem_hash = bitcoin::hashes::sha256::Hash::hash(redeem_script.as_bytes());
    bitcoin::blockdata::script::Builder::new()
        .push_int(0)
        .push_slice(redeem_hash.to_byte_array())
        .into_script()
}

/// Build a REAL funding transaction with actual ECDSA signatures
pub fn build_and_sign_funding_transaction(
    initiator_inputs: Vec<SignableInput>,
    responder_inputs: Vec<SignableInput>,
    initiator_key: &SecretKey,
    responder_key: &SecretKey,
    funding_output_sats: u64,
    change_initiator_sats: u64,
    change_responder_sats: u64,
    feerate_kw: u32,
) -> Result<FundingTransaction> {
    let secp = Secp256k1::new();

    // Build unsigned transaction
    let mut tx = Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::locktime::absolute::LockTime::ZERO,
        input: Vec::new(),
        output: Vec::new(),
    };

    // Add all inputs (initiator first, then responder)
    for input in &initiator_inputs {
        tx.input.push(TxIn {
            previous_output: OutPoint {
                txid: input.txid,
                vout: input.vout,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        });
    }

    for input in &responder_inputs {
        tx.input.push(TxIn {
            previous_output: OutPoint {
                txid: input.txid,
                vout: input.vout,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        });
    }

    // Derive pubkeys from secret keys
    let initiator_pubkey = secp256k1::PublicKey::from_secret_key(&secp, initiator_key);
    let responder_pubkey = secp256k1::PublicKey::from_secret_key(&secp, responder_key);

    // Build proper P2WSH 2-of-2 multisig funding output (BOLT 3)
    // BOLT 3: sort pubkeys lexicographically by 33-byte compressed serialization
    let funding_script = make_p2wsh_funding_script(&initiator_pubkey, &responder_pubkey);

    // Create P2WPKH scripts for change outputs
    let initiator_pubkey_bytes = initiator_pubkey.serialize();
    let initiator_hash = bitcoin::hashes::hash160::Hash::hash(&initiator_pubkey_bytes);
    let initiator_change_script = bitcoin::blockdata::script::Builder::new()
        .push_int(0)
        .push_slice(initiator_hash.to_byte_array())
        .into_script();

    let responder_pubkey_bytes = responder_pubkey.serialize();
    let responder_hash = bitcoin::hashes::hash160::Hash::hash(&responder_pubkey_bytes);
    let responder_change_script = bitcoin::blockdata::script::Builder::new()
        .push_int(0)
        .push_slice(responder_hash.to_byte_array())
        .into_script();

    // Add outputs
    if funding_output_sats > 0 {
        tx.output.push(TxOut {
            value: Amount::from_sat(funding_output_sats),
            script_pubkey: funding_script,
        });
    }

    if change_initiator_sats > 546 {
        tx.output.push(TxOut {
            value: Amount::from_sat(change_initiator_sats),
            script_pubkey: initiator_change_script.into(),
        });
    }

    if change_responder_sats > 546 {
        tx.output.push(TxOut {
            value: Amount::from_sat(change_responder_sats),
            script_pubkey: responder_change_script.into(),
        });
    }

    // Sign all inputs with proper BIP143 witness sighash
    let mut all_inputs = initiator_inputs.clone();
    all_inputs.extend(responder_inputs.clone());

    for (idx, input) in all_inputs.iter().enumerate() {
        let (key, is_initiator) = if idx < initiator_inputs.len() {
            (initiator_key, true)
        } else {
            (responder_key, false)
        };
        sign_witness_input(&mut tx, idx, key, input, &secp)?;
    }

    // Serialize and compute txid
    let serialized = bitcoin::consensus::serialize(&tx);
    let txid_hash = bitcoin::hashes::sha256d::Hash::hash(&serialized);
    let txid = Txid::from_byte_array(txid_hash.to_byte_array());

    let raw_hex = serialize_hex(&tx);

    Ok(FundingTransaction {
        txid: txid.to_string(),
        raw_hex,
    })
}

/// Sign a witness input with proper BIP143 sighashing
fn sign_witness_input(
    tx: &mut Transaction,
    input_idx: usize,
    secret_key: &SecretKey,
    input: &SignableInput,
    secp: &Secp256k1<secp256k1::All>,
) -> Result<()> {
    use bitcoin::sighash::{SighashCache, EcdsaSighashType};

    // Get the public key from secret key
    let pubkey = secp256k1::PublicKey::from_secret_key(secp, secret_key);
    let pubkey_bytes = pubkey.serialize();

    // Compute BIP143 witness sighash for P2WPKH input
    // Scope the cache so it's dropped before we modify tx
    let sighash = {
        let mut sighash_cache = SighashCache::new(&*tx);
        sighash_cache
            .p2wpkh_signature_hash(
                input_idx,
                &input.script_pubkey,
                Amount::from_sat(input.amount_sats),
                EcdsaSighashType::All,
            )
            .map_err(|e| anyhow!("Failed to compute sighash: {}", e))?
    };

    // Sign the sighash
    let msg = Message::from_digest(sighash.to_byte_array());
    let signature = secp.sign_ecdsa(msg, secret_key);

    // Create witness: [signature+sighash_flag, pubkey]
    let mut witness = Witness::new();
    let mut sig_bytes = signature.serialize_der().to_vec();
    sig_bytes.push(0x01);  // SIGHASH_ALL flag (0x01)
    witness.push(sig_bytes);
    witness.push(pubkey_bytes);

    tx.input[input_idx].witness = witness;

    Ok(())
}

/// Build and sign a cooperative channel close transaction.
///
/// Spends the 2-of-2 P2WSH funding output. Both parties sign with SIGHASH_ALL.
/// The witness stack for P2WSH 2-of-2 is:
///   OP_0 <sig_a> <sig_b> <redeem_script>
///
/// Returns the signed tx hex ready to broadcast.
pub fn build_cooperative_close(
    funding_txid: &str,
    funding_vout: u32,
    funding_amount_sats: u64,
    alice_key: &SecretKey,
    bob_key: &SecretKey,
    alice_close_sats: u64,  // how much Alice gets (caller already subtracted fee)
    bob_close_sats: u64,    // how much Bob gets   (caller already subtracted fee)
) -> Result<FundingTransaction> {
    use bitcoin::sighash::{SighashCache, EcdsaSighashType};

    let secp = Secp256k1::new();
    let alice_pk = secp256k1::PublicKey::from_secret_key(&secp, alice_key);
    let bob_pk   = secp256k1::PublicKey::from_secret_key(&secp, bob_key);

    // Reconstruct the redeem script (same BOLT 3 lexicographic sort)
    let a = alice_pk.serialize();
    let b = bob_pk.serialize();
    let (min_key, max_key) = if a <= b { (a, b) } else { (b, a) };
    let redeem_script = bitcoin::blockdata::script::Builder::new()
        .push_int(2)
        .push_slice(min_key)
        .push_slice(max_key)
        .push_int(2)
        .push_opcode(bitcoin::blockdata::opcodes::all::OP_CHECKMULTISIG)
        .into_script();

    // P2WSH scriptPubKey (what the funding output looks like on-chain)
    let redeem_hash = bitcoin::hashes::sha256::Hash::hash(redeem_script.as_bytes());
    let funding_script_pubkey = bitcoin::blockdata::script::Builder::new()
        .push_int(0)
        .push_slice(redeem_hash.to_byte_array())
        .into_script();

    // Validate: the implicit fee (funding_amount - alice - bob) must be non-negative.
    // The caller is responsible for subtracting the fee from alice_close_sats/bob_close_sats
    // before calling this function. We just verify the outputs don't exceed the input.
    let total_out = alice_close_sats + bob_close_sats;
    if total_out > funding_amount_sats {
        return Err(anyhow!(
            "Close amounts ({} + {} = {}) exceed funding amount ({})",
            alice_close_sats, bob_close_sats, total_out, funding_amount_sats
        ));
    }
    // The implicit fee is funding_amount_sats - total_out; validate it's reasonable
    let implicit_fee = funding_amount_sats - total_out;
    if implicit_fee == 0 {
        return Err(anyhow!("Close tx would have zero fee — miners won't confirm it"));
    }

    // Parse the funding txid
    let funding_txid_parsed = Txid::from_str(funding_txid)
        .map_err(|e| anyhow!("Invalid funding txid: {}", e))?;

    // Build the closing transaction
    let mut tx = Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::locktime::absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint { txid: funding_txid_parsed, vout: funding_vout },
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: Vec::new(),
    };

    // Alice's output (P2WPKH)
    if alice_close_sats > 546 {
        let alice_hash = bitcoin::hashes::hash160::Hash::hash(&alice_pk.serialize());
        let alice_script = bitcoin::blockdata::script::Builder::new()
            .push_int(0).push_slice(alice_hash.to_byte_array()).into_script();
        tx.output.push(TxOut {
            value: Amount::from_sat(alice_close_sats),
            script_pubkey: alice_script,
        });
    }

    // Bob's output (P2WPKH)
    if bob_close_sats > 546 {
        let bob_hash = bitcoin::hashes::hash160::Hash::hash(&bob_pk.serialize());
        let bob_script = bitcoin::blockdata::script::Builder::new()
            .push_int(0).push_slice(bob_hash.to_byte_array()).into_script();
        tx.output.push(TxOut {
            value: Amount::from_sat(bob_close_sats),
            script_pubkey: bob_script,
        });
    }

    // Compute BIP143 sighash for the P2WSH input
    // For P2WSH, the script_code is the redeem_script itself
    let sighash = {
        let mut cache = SighashCache::new(&tx);
        cache.p2wsh_signature_hash(
            0,
            &redeem_script,
            Amount::from_sat(funding_amount_sats),
            EcdsaSighashType::All,
        ).map_err(|e| anyhow!("Sighash error: {}", e))?
    };

    let msg = Message::from_digest(sighash.to_byte_array());
    let sig_alice = secp.sign_ecdsa(msg, alice_key);
    let sig_bob   = secp.sign_ecdsa(msg, bob_key);

    // Build P2WSH witness: OP_0 <sig_alice> <sig_bob> <redeem_script>
    // OP_0 is the OP_CHECKMULTISIG bug workaround (extra empty element)
    // Signatures must match pubkey order in redeem script (min_key first)
    let (sig_min, sig_max) = if a <= b {
        (sig_alice, sig_bob) // alice is min_key
    } else {
        (sig_bob, sig_alice) // bob is min_key
    };

    let mut witness = Witness::new();
    witness.push(vec![]); // OP_0 (OP_CHECKMULTISIG bug)
    let mut sig_min_bytes = sig_min.serialize_der().to_vec(); sig_min_bytes.push(0x01);
    let mut sig_max_bytes = sig_max.serialize_der().to_vec(); sig_max_bytes.push(0x01);
    witness.push(sig_min_bytes);
    witness.push(sig_max_bytes);
    witness.push(redeem_script.to_bytes());
    tx.input[0].witness = witness;

    let serialized = bitcoin::consensus::serialize(&tx);
    let txid_hash = bitcoin::hashes::sha256d::Hash::hash(&serialized);
    let txid = Txid::from_byte_array(txid_hash.to_byte_array());

    Ok(FundingTransaction {
        txid: txid.to_string(),
        raw_hex: serialize_hex(&tx),
    })
}

/// Sign a single P2WPKH input and return the witness stack as hex strings.
/// Used by Alice to pre-sign her inputs before handing off to Bob.
/// Pre-sign a P2WPKH input so the witness can be embedded in a partial tx handed off to a
/// counterparty. Uses SIGHASH_ANYONECANPAY|SIGHASH_NONE (0x82) so the signature remains
/// valid even after the counterparty adds their own inputs and the output set is finalised.
/// (SIGHASH_ALL commits to hashPrevouts across ALL inputs and to hashOutputs — both change
/// when the counterparty adds their contribution, which would make an ALL sig invalid.)
pub fn sign_input_to_witness(
    tx: &Transaction,
    input_idx: usize,
    secret_key: &SecretKey,
    script_pubkey: &ScriptBuf,
    amount_sats: u64,
) -> Result<Vec<String>> {
    use bitcoin::sighash::{SighashCache, EcdsaSighashType};
    let secp = Secp256k1::new();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, secret_key);
    let sighash = {
        let mut cache = SighashCache::new(tx);
        cache.p2wpkh_signature_hash(
            input_idx,
            script_pubkey,
            Amount::from_sat(amount_sats),
            EcdsaSighashType::NonePlusAnyoneCanPay,
        ).map_err(|e| anyhow!("Sighash error: {}", e))?
    };
    let msg = Message::from_digest(sighash.to_byte_array());
    let sig = secp.sign_ecdsa(msg, secret_key);
    let mut sig_bytes = sig.serialize_der().to_vec();
    sig_bytes.push(0x82);  // SIGHASH_ANYONECANPAY | SIGHASH_NONE
    Ok(vec![hex::encode(sig_bytes), hex::encode(pubkey.serialize())])
}

/// Estimate transaction weight (P2WPKH inputs/outputs)
pub fn estimate_tx_weight(num_inputs: usize, num_outputs: usize) -> u64 {
    let input_wu = num_inputs as u64 * 272;   // P2WPKH input: ~68 bytes × 4
    let output_wu = num_outputs as u64 * 31;  // P2WPKH output: ~31 bytes × 4
    let overhead_wu = 40u64;                   // version + locktime
    input_wu + output_wu + overhead_wu
}

/// Estimate fee in sats
pub fn estimate_fee_sats(weight_wu: u64, feerate_kw: u32) -> u64 {
    weight_wu.saturating_mul(feerate_kw as u64) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fee_estimation() {
        let weight = estimate_tx_weight(2, 2);
        assert!(weight > 0);

        let fee = estimate_fee_sats(weight, 2500);
        assert!(fee > 0);
    }

    #[test]
    fn test_weight_calculation() {
        // P2WPKH: 2 inputs × 272 + 2 outputs × 31 + 40 overhead = 690 WU
        let weight = estimate_tx_weight(2, 2);
        assert_eq!(weight, 2*272 + 2*31 + 40);
    }
}
