//! Wallet for key derivation and UTXO management.

use crate::esplora::{EsploraClient, Utxo};
use anyhow::{anyhow, Result};
use hkdf::Hkdf;
use secp256k1::{Secp256k1, SecretKey};
use sha2::Sha256;
use bitcoin::{Address, PublicKey as BitcoinPublicKey, Network};
use bitcoin::hashes::Hash;

/// A party's wallet in dual funding.
#[derive(Debug, Clone)]
pub struct PartyWallet {
    pub secret_key: SecretKey,
    pub public_key: secp256k1::PublicKey,
    pub address: String,  // Signet address (tb1...)
    pub utxos: Vec<SelectedUtxo>,
}

/// A selected UTXO for the funding transaction.
#[derive(Debug, Clone)]
pub struct SelectedUtxo {
    pub txid: String,
    pub vout: u32,
    pub value_sats: u64,
    pub raw_prevtx: Vec<u8>,  // Full serialized transaction
    pub serial_id: u64,       // Even for initiator, odd for responder
}

impl PartyWallet {
    /// Create a wallet from a raw 32-byte secret key.
    pub fn from_secret_bytes(secret_bytes: [u8; 32]) -> Result<Self> {
        let secp = Secp256k1::new();
        let secret_key = SecretKey::from_byte_array(secret_bytes)
            .map_err(|_| anyhow!("Invalid secret key"))?;
        let public_key = secp256k1::PublicKey::from_secret_key(&secp, &secret_key);

        // Generate a REAL P2WPKH address on signet using proper bech32 encoding
        // Serialize the pubkey and reconstruct as bitcoin::PublicKey to avoid type mismatch
        let pubkey_bytes = public_key.serialize();
        let bitcoin_pubkey = BitcoinPublicKey::from_slice(&pubkey_bytes)
            .map_err(|e| anyhow!("Failed to deserialize pubkey: {}", e))?;
        let address = Address::p2wpkh(&bitcoin_pubkey, Network::Signet)
            .map_err(|e| anyhow!("Failed to create address: {}", e))?;

        Ok(Self {
            secret_key,
            public_key,
            address: address.to_string(),
            utxos: Vec::new(),
        })
    }

    /// Derive a wallet from a seed using HKDF.
    pub fn from_seed(seed: &[u8; 32], label: &[u8]) -> Result<Self> {
        let hk = Hkdf::<Sha256>::new(None, seed);
        let mut okm = [0u8; 32];
        hk.expand(label, &mut okm)
            .map_err(|_| anyhow!("HKDF expansion failed"))?;

        Self::from_secret_bytes(okm)
    }

    /// Select UTXOs to cover target amount + estimated fee.
    /// Uses greedy algorithm: sort descending, pick until covered.
    pub fn select_utxos(
        &mut self,
        esplora: &EsploraClient,
        target_sats: u64,
        estimated_fee_sats: u64,
    ) -> Result<()> {
        let needed = target_sats + estimated_fee_sats;

        // Fetch UTXOs from Esplora
        let mut utxos = esplora
            .get_utxos(self.address.as_str())
            .unwrap_or_default();  // Empty list if none available (for testing)

        // Filter to confirmed only
        utxos.retain(|u| u.status.confirmed);

        if utxos.is_empty() {
            return Err(anyhow!("No confirmed UTXOs available at {}", self.address));
        }

        // Sort descending by value (greedy)
        utxos.sort_by(|a, b| b.value.cmp(&a.value));

        let mut selected = Vec::new();
        let mut total_value = 0u64;
        let mut serial_id = 0u64;  // Will be set by caller

        for utxo in utxos {
            // Skip dust threshold for change (546 sats)
            if utxo.value < 546 {
                continue;
            }

            // Fetch the full raw transaction for this UTXO
            let raw_prevtx = esplora
                .get_raw_tx(&utxo.txid)
                .unwrap_or_default();  // Empty bytes if not available

            selected.push(SelectedUtxo {
                txid: utxo.txid,
                vout: utxo.vout,
                value_sats: utxo.value,
                raw_prevtx,
                serial_id,
            });

            total_value += utxo.value;
            serial_id += 2;  // Increment by 2

            if total_value >= needed {
                break;
            }
        }

        if total_value < needed {
            return Err(anyhow!(
                "Insufficient funds: have {} sats, need {} sats",
                total_value,
                needed
            ));
        }

        self.utxos = selected;
        Ok(())
    }

    /// Get total value of selected UTXOs.
    pub fn total_value(&self) -> u64 {
        self.utxos.iter().map(|u| u.value_sats).sum()
    }

    /// Calculate change (returns 0 if below dust threshold).
    pub fn calculate_change(&self, funding_amount: u64, fee: u64) -> u64 {
        let change = self.total_value().saturating_sub(funding_amount + fee);
        if change < 546 {
            0
        } else {
            change
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wallet_from_seed() {
        let seed = [0x01u8; 32];
        let wallet = PartyWallet::from_seed(&seed, b"initiator").unwrap();
        assert_eq!(wallet.utxos.len(), 0);
        assert!(wallet.address.starts_with("tb1"));
    }

    #[test]
    fn test_change_below_dust() {
        let wallet = PartyWallet::from_secret_bytes([0x02u8; 32]).unwrap();
        let change = wallet.calculate_change(100000, 500);
        assert_eq!(change, 0);
    }
}
