//! BOLT type definitions and constants.

use crate::error::BoltError;
use crate::wire::WireFormat;

/// Maximum size for a BOLT message payload.
pub const MAX_MESSAGE_SIZE: usize = 65535;

/// Size of a channel ID in bytes.
pub const CHANNEL_ID_SIZE: usize = 32;

/// Size of a chain hash in bytes.
pub const CHAIN_HASH_SIZE: usize = 32;

/// Size of a transaction ID in bytes.
pub const TXID_SIZE: usize = 32;

/// Size of a compact ECDSA signature in bytes.
pub const COMPACT_SIGNATURE_SIZE: usize = 64;

/// Size of a compressed secp256k1 public key in bytes.
pub const PUBLIC_KEY_SIZE: usize = 33;

/// Bitcoin signet genesis block chain hash (in internal byte order).
pub const SIGNET_CHAIN_HASH: [u8; CHAIN_HASH_SIZE] = [
    0xf6, 0x1e, 0xee, 0x3b, 0x63, 0xa3, 0x80, 0xa4, 0x77, 0xa0, 0x63, 0xaf, 0x32, 0xb2, 0xbb,
    0xc9, 0x7c, 0x9f, 0xf9, 0xf0, 0x1f, 0x2c, 0x42, 0x25, 0xe9, 0x73, 0x98, 0x81, 0x08, 0x00,
    0x00, 0x00,
];

/// A 32-byte channel identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChannelId([u8; CHANNEL_ID_SIZE]);

impl ChannelId {
    /// Create a new channel ID from raw bytes.
    #[must_use]
    pub const fn new(bytes: [u8; CHANNEL_ID_SIZE]) -> Self {
        Self(bytes)
    }

    /// Get the raw bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; CHANNEL_ID_SIZE] {
        &self.0
    }
}

impl std::fmt::Display for ChannelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", hex::encode(self.0))
    }
}

impl WireFormat for ChannelId {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        let bytes: [u8; CHANNEL_ID_SIZE] = WireFormat::read(data)?;
        Ok(Self(bytes))
    }

    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }
}

/// Variable-length big-endian integer (BOLT BigSize encoding).
///
/// - `0x00–0xFC`: 1 byte (value as-is)
/// - `0xFD` + 2 BE bytes: values 0xFD–0xFFFF
/// - `0xFE` + 4 BE bytes: values 0x10000–0xFFFFFFFF
/// - `0xFF` + 8 BE bytes: values > 0xFFFFFFFF
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BigSize(pub u64);

impl BigSize {
    /// Encode to bytes (without length prefix).
    fn to_bytes(self) -> Vec<u8> {
        match self.0 {
            0..=0xFC => vec![self.0 as u8],
            0xFD..=0xFFFF => {
                let mut v = vec![0xFD];
                v.extend_from_slice(&(self.0 as u16).to_be_bytes());
                v
            }
            0x10000..=0xFFFFFFFF => {
                let mut v = vec![0xFE];
                v.extend_from_slice(&(self.0 as u32).to_be_bytes());
                v
            }
            _ => {
                let mut v = vec![0xFF];
                v.extend_from_slice(&self.0.to_be_bytes());
                v
            }
        }
    }

    /// Decode from bytes.
    fn from_bytes(data: &mut &[u8]) -> Result<Self, BoltError> {
        if data.is_empty() {
            return Err(BoltError::BigSizeTruncated);
        }

        let first = data[0];
        *data = &data[1..];

        let val = match first {
            0..=0xFC => first as u64,
            0xFD => {
                if data.len() < 2 {
                    return Err(BoltError::BigSizeTruncated);
                }
                let bytes: [u8; 2] = [data[0], data[1]];
                *data = &data[2..];
                let val = u16::from_be_bytes(bytes) as u64;
                if val < 0xFD {
                    return Err(BoltError::BigSizeNotMinimal);
                }
                val
            }
            0xFE => {
                if data.len() < 4 {
                    return Err(BoltError::BigSizeTruncated);
                }
                let bytes: [u8; 4] = [data[0], data[1], data[2], data[3]];
                *data = &data[4..];
                let val = u32::from_be_bytes(bytes) as u64;
                if val < 0x10000 {
                    return Err(BoltError::BigSizeNotMinimal);
                }
                val
            }
            0xFF => {
                if data.len() < 8 {
                    return Err(BoltError::BigSizeTruncated);
                }
                let bytes: [u8; 8] = [data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7]];
                *data = &data[8..];
                let val = u64::from_be_bytes(bytes);
                if val < 0x100000000 {
                    return Err(BoltError::BigSizeNotMinimal);
                }
                val
            }
        };

        Ok(BigSize(val))
    }
}

impl std::fmt::Display for BigSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl WireFormat for BigSize {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        Self::from_bytes(data)
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.to_bytes());
    }
}

/// A 32-byte transaction ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Txid([u8; TXID_SIZE]);

impl Txid {
    /// Create a new txid from raw bytes.
    #[must_use]
    pub const fn new(bytes: [u8; TXID_SIZE]) -> Self {
        Self(bytes)
    }

    /// Get the raw bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; TXID_SIZE] {
        &self.0
    }
}

impl std::fmt::Display for Txid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", hex::encode(self.0))
    }
}

impl WireFormat for Txid {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        let bytes: [u8; TXID_SIZE] = WireFormat::read(data)?;
        Ok(Self(bytes))
    }

    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bigsize_encode_decode() {
        let cases = vec![
            (0u64, vec![0x00]),
            (0xFC, vec![0xFC]),
            (0xFD, vec![0xFD, 0x00, 0xFD]),
            (0xFFFF, vec![0xFD, 0xFF, 0xFF]),
            (0x10000, vec![0xFE, 0x00, 0x01, 0x00, 0x00]),
            (0xFFFFFFFF, vec![0xFE, 0xFF, 0xFF, 0xFF, 0xFF]),
        ];

        for (val, expected_bytes) in cases {
            let encoded = BigSize(val).to_bytes();
            assert_eq!(encoded, expected_bytes, "encode {val}");

            let mut cursor = encoded.as_slice();
            let decoded = BigSize::from_bytes(&mut cursor).unwrap();
            assert_eq!(decoded.0, val, "decode {val}");
            assert_eq!(cursor.len(), 0, "cursor fully consumed for {val}");
        }
    }

    #[test]
    fn bigsize_not_minimal() {
        // FD encoding when < 0xFD
        let mut data = &vec![0xFD, 0x00, 0xFC][..];
        assert_eq!(
            BigSize::from_bytes(&mut data),
            Err(BoltError::BigSizeNotMinimal)
        );
    }

    #[test]
    fn channel_id_roundtrip() {
        let id = ChannelId::new([0xAB; CHANNEL_ID_SIZE]);
        let mut out = Vec::new();
        id.write(&mut out);
        assert_eq!(out.len(), CHANNEL_ID_SIZE);

        let mut cursor = out.as_slice();
        let decoded = ChannelId::read(&mut cursor).unwrap();
        assert_eq!(decoded, id);
    }
}
