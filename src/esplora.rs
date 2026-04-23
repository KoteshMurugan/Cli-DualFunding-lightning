//! Esplora API client for Bitcoin signet.

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Bitcoin signet Esplora API client.
#[derive(Debug, Clone)]
pub struct EsploraClient {
    base_url: String,
}

/// UTXO from Esplora.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Utxo {
    pub txid: String,
    pub vout: u32,
    pub value: u64,
    pub status: UtxoStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtxoStatus {
    pub confirmed: bool,
    #[serde(default)]
    pub block_height: Option<u32>,
}

/// Transaction status from Esplora.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxStatus {
    pub confirmed: bool,
    #[serde(default)]
    pub block_height: Option<u32>,
    #[serde(default)]
    pub block_hash: Option<String>,
    #[serde(default)]
    pub block_time: Option<u64>,
}

impl EsploraClient {
    /// Create a new Esplora client.
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    /// Fetch UTXOs for an address.
    pub fn get_utxos(&self, address: &str) -> Result<Vec<Utxo>> {
        let url = format!("{}/address/{}/utxo", self.base_url, address);
        let response = ureq::get(&url)
            .call()
            .with_context(|| format!("Failed to fetch UTXOs for {}", address))?;

        response
            .into_json::<Vec<Utxo>>()
            .with_context(|| format!("Failed to parse UTXO JSON from {}", url))
    }

    /// Fetch raw transaction bytes (hex-encoded).
    pub fn get_raw_tx(&self, txid: &str) -> Result<Vec<u8>> {
        let url = format!("{}/tx/{}/hex", self.base_url, txid);
        let response = ureq::get(&url)
            .call()
            .with_context(|| format!("Failed to fetch raw tx {}", txid))?;

        let hex: String = response
            .into_string()
            .with_context(|| format!("Failed to read response for {}", url))?;

        hex::decode(hex.trim())
            .with_context(|| format!("Invalid hex in transaction {}", txid))
    }

    /// Broadcast a raw transaction.
    pub fn broadcast_tx(&self, raw_tx_hex: &str) -> Result<String> {
        let url = format!("{}/tx", self.base_url);
        let response = ureq::post(&url)
            .set("Content-Type", "text/plain")
            .send_string(raw_tx_hex)
            .with_context(|| format!("Failed to broadcast transaction to {}", url))?;

        response
            .into_string()
            .with_context(|| "Failed to read broadcast response".to_string())
            .map(|txid| txid.trim().to_string())
    }

    /// Get transaction status.
    pub fn get_tx_status(&self, txid: &str) -> Result<TxStatus> {
        let url = format!("{}/tx/{}/status", self.base_url, txid);
        let response = ureq::get(&url)
            .call()
            .with_context(|| format!("Failed to fetch tx status for {}", txid))?;

        response
            .into_json::<TxStatus>()
            .with_context(|| format!("Failed to parse status JSON from {}", url))
    }

    /// Get current fee estimates (sat/vB by confirmation target).
    pub fn get_fee_estimates(&self) -> Result<HashMap<String, f64>> {
        let url = format!("{}/fee-estimates", self.base_url);
        let response = ureq::get(&url)
            .call()
            .with_context(|| format!("Failed to fetch fee estimates from {}", url))?;

        response
            .into_json::<HashMap<String, f64>>()
            .with_context(|| format!("Failed to parse fee estimates JSON from {}", url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]  // Only run with --ignored flag; requires network
    fn test_live_utxo_fetch() {
        let client = EsploraClient::new("https://mutinynet.com/api");
        // Use a known address with funds (or derive your own)
        let result = client.get_utxos("tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
        if let Ok(utxos) = result {
            println!("UTXOs: {:?}", utxos);
        }
    }
}
