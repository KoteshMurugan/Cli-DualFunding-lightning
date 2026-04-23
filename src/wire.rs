//! Wire format encoding and decoding trait.

use crate::error::BoltError;
use crate::types::{COMPACT_SIGNATURE_SIZE, PUBLIC_KEY_SIZE};
use secp256k1::PublicKey;

/// Wire format serialization for BOLT messages.
///
/// Uses a mutable reference cursor pattern for zero-copy reading:
/// - `read` consumes bytes from `&mut &[u8]`, advancing the slice
/// - `write` appends to a `Vec<u8>`
pub trait WireFormat: Sized {
    /// Decode from wire format, advancing the input cursor.
    fn read(data: &mut &[u8]) -> Result<Self, BoltError>;

    /// Encode to wire format.
    fn write(&self, out: &mut Vec<u8>);
}

// Macro to implement WireFormat for fixed-width integer types
macro_rules! impl_wire_format_int {
    ($ty:ty) => {
        impl WireFormat for $ty {
            fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
                const SIZE: usize = std::mem::size_of::<$ty>();
                if data.len() < SIZE {
                    return Err(BoltError::Truncated {
                        expected: SIZE,
                        actual: data.len(),
                    });
                }
                let bytes = &data[..SIZE];
                *data = &data[SIZE..];
                Ok(<$ty>::from_be_bytes(bytes.try_into().unwrap()))
            }

            fn write(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_be_bytes());
            }
        }
    };
}

impl_wire_format_int!(u8);
impl_wire_format_int!(u16);
impl_wire_format_int!(u32);
impl_wire_format_int!(u64);
impl_wire_format_int!(i64);

// Fixed-size byte arrays
impl<const N: usize> WireFormat for [u8; N] {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        if data.len() < N {
            return Err(BoltError::Truncated {
                expected: N,
                actual: data.len(),
            });
        }
        let bytes = &data[..N];
        *data = &data[N..];
        Ok(bytes.try_into().unwrap())
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self);
    }
}

// Variable-length byte vector (u16 length prefix)
impl WireFormat for Vec<u8> {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        let len = u16::read(data)? as usize;
        if data.len() < len {
            return Err(BoltError::Truncated {
                expected: len,
                actual: data.len(),
            });
        }
        let bytes = data[..len].to_vec();
        *data = &data[len..];
        Ok(bytes)
    }

    fn write(&self, out: &mut Vec<u8>) {
        (self.len() as u16).write(out);
        out.extend_from_slice(self);
    }
}

// secp256k1 public key (33 bytes compressed)
impl WireFormat for PublicKey {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        let bytes: [u8; PUBLIC_KEY_SIZE] = WireFormat::read(data)?;
        PublicKey::from_slice(&bytes).map_err(|_| BoltError::InvalidPublicKey(bytes))
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.serialize());
    }
}

// Schnorr signature (64 bytes)
impl WireFormat for secp256k1::schnorr::Signature {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        let bytes: [u8; COMPACT_SIGNATURE_SIZE] = WireFormat::read(data)?;
        Ok(secp256k1::schnorr::Signature::from_byte_array(bytes))
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self.as_ref());
    }
}

// ECDSA signature (64 bytes compact format)
impl WireFormat for secp256k1::ecdsa::Signature {
    fn read(data: &mut &[u8]) -> Result<Self, BoltError> {
        let bytes: [u8; COMPACT_SIGNATURE_SIZE] = WireFormat::read(data)?;
        secp256k1::ecdsa::Signature::from_compact(&bytes)
            .map_err(|_| BoltError::InvalidSignature(bytes))
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.serialize_compact());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_u16() {
        let val: u16 = 0x1234;
        let mut out = Vec::new();
        val.write(&mut out);
        assert_eq!(out, vec![0x12, 0x34]);

        let mut cursor = out.as_slice();
        let decoded = u16::read(&mut cursor).unwrap();
        assert_eq!(decoded, val);
        assert!(cursor.is_empty());
    }

    #[test]
    fn wire_u64() {
        let val: u64 = 0x0102030405060708;
        let mut out = Vec::new();
        val.write(&mut out);
        assert_eq!(
            out,
            vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );

        let mut cursor = out.as_slice();
        let decoded = u64::read(&mut cursor).unwrap();
        assert_eq!(decoded, val);
    }

    #[test]
    fn wire_i64() {
        let val: i64 = -1000;
        let mut out = Vec::new();
        val.write(&mut out);

        let mut cursor = out.as_slice();
        let decoded = i64::read(&mut cursor).unwrap();
        assert_eq!(decoded, val);
    }

    #[test]
    fn wire_bytes_array() {
        let bytes: [u8; 4] = [0xAA, 0xBB, 0xCC, 0xDD];
        let mut out = Vec::new();
        bytes.write(&mut out);
        assert_eq!(out, vec![0xAA, 0xBB, 0xCC, 0xDD]);

        let mut cursor = out.as_slice();
        let decoded: [u8; 4] = WireFormat::read(&mut cursor).unwrap();
        assert_eq!(decoded, bytes);
    }

    #[test]
    fn wire_vec() {
        let vec: Vec<u8> = vec![0x01, 0x02, 0x03];
        let mut out = Vec::new();
        vec.write(&mut out);
        // u16 length (3) + data
        assert_eq!(out, vec![0x00, 0x03, 0x01, 0x02, 0x03]);

        let mut cursor = out.as_slice();
        let decoded: Vec<u8> = WireFormat::read(&mut cursor).unwrap();
        assert_eq!(decoded, vec);
    }

    #[test]
    fn wire_truncated() {
        let mut data = &vec![0x01][..];
        let result: Result<u16, _> = u16::read(&mut data);
        assert_eq!(
            result,
            Err(BoltError::Truncated {
                expected: 2,
                actual: 1
            })
        );
    }

    #[test]
    fn wire_public_key() {
        let secp = secp256k1::Secp256k1::new();
        let sk = secp256k1::SecretKey::from_byte_array([1; 32]).unwrap();
        let pk = secp256k1::PublicKey::from_secret_key(&secp, &sk);

        let mut out = Vec::new();
        pk.write(&mut out);
        assert_eq!(out.len(), 33);

        let mut cursor = out.as_slice();
        let decoded = PublicKey::read(&mut cursor).unwrap();
        assert_eq!(decoded, pk);
    }
}
