//! BOLT encoding and decoding errors.

use std::fmt;

/// Errors that can occur during BOLT message encoding/decoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoltError {
    /// Not enough bytes to decode (message or field truncated)
    Truncated { expected: usize, actual: usize },
    /// Unknown even message type (must close connection per BOLT 1)
    UnknownEvenType(u16),
    /// The bytes do not represent a valid compressed secp256k1 public key
    InvalidPublicKey([u8; 33]),
    /// The bytes do not represent a valid compact ECDSA signature
    InvalidSignature([u8; 64]),
    /// `BigSize` not minimally encoded
    BigSizeNotMinimal,
    /// `BigSize` truncated (unexpected EOF)
    BigSizeTruncated,
    /// TLV type not in strictly increasing order
    TlvNotIncreasing { previous: u64, current: u64 },
    /// TLV length exceeds remaining bytes
    TlvLengthOverflow,
    /// Unknown even TLV type (must reject per BOLT 1)
    TlvUnknownEvenType(u64),
    /// Invalid serial_id parity for dual funding
    InvalidSerialIdParity { serial_id: u64, expected_even: bool },
}

impl fmt::Display for BoltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { expected, actual } => {
                write!(f, "TRUNCATED expected {expected} got {actual}")
            }
            Self::UnknownEvenType(t) => write!(f, "UNKNOWN_EVEN_TYPE {t}"),
            Self::InvalidPublicKey(pk) => write!(f, "INVALID_PUBLIC_KEY {}", hex::encode(pk)),
            Self::InvalidSignature(sig) => write!(f, "INVALID_SIGNATURE {}", hex::encode(sig)),
            Self::BigSizeNotMinimal => write!(f, "BIGSIZE_NOT_MINIMAL"),
            Self::BigSizeTruncated => write!(f, "BIGSIZE_TRUNCATED"),
            Self::TlvNotIncreasing { previous, current } => {
                write!(f, "TLV_NOT_INCREASING previous {previous} current {current}")
            }
            Self::TlvLengthOverflow => write!(f, "TLV_LENGTH_OVERFLOW"),
            Self::TlvUnknownEvenType(t) => write!(f, "TLV_UNKNOWN_EVEN_TYPE {t}"),
            Self::InvalidSerialIdParity {
                serial_id,
                expected_even,
            } => {
                let parity = if *expected_even { "even" } else { "odd" };
                write!(
                    f,
                    "INVALID_SERIAL_ID_PARITY {} (expected {})",
                    serial_id, parity
                )
            }
        }
    }
}

impl std::error::Error for BoltError {}
