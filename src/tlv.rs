//! TLV (Type-Length-Value) stream encoding and decoding.

use crate::error::BoltError;
use crate::types::BigSize;
use crate::wire::WireFormat;

/// A single TLV record with type and value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlvRecord {
    pub tlv_type: u64,
    pub value: Vec<u8>,
}

/// A stream of TLV records.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TlvStream {
    records: Vec<TlvRecord>,
}

impl TlvStream {
    /// Create an empty TLV stream.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a record to the stream.
    pub fn add(&mut self, tlv_type: u64, value: Vec<u8>) {
        self.records.push(TlvRecord { tlv_type, value });
    }

    /// Encode to wire format.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for record in &self.records {
            BigSize(record.tlv_type).write(&mut out);
            (record.value.len() as u16).write(&mut out);
            out.extend_from_slice(&record.value);
        }
        out
    }

    /// Decode from wire format without validating type ordering.
    pub fn decode(data: &[u8]) -> Result<Self, BoltError> {
        let mut cursor = data;
        let mut records = Vec::new();
        let mut prev_type: Option<u64> = None;

        while !cursor.is_empty() {
            let tlv_type = BigSize::read(&mut cursor)?.0;

            // Type must be strictly increasing
            if let Some(prev) = prev_type {
                if tlv_type <= prev {
                    return Err(BoltError::TlvNotIncreasing {
                        previous: prev,
                        current: tlv_type,
                    });
                }
            }
            prev_type = Some(tlv_type);

            let len = u16::read(&mut cursor)? as usize;
            if cursor.len() < len {
                return Err(BoltError::TlvLengthOverflow);
            }

            let value = cursor[..len].to_vec();
            cursor = &cursor[len..];

            records.push(TlvRecord { tlv_type, value });
        }

        Ok(TlvStream { records })
    }

    /// Decode from wire format, validating known even types.
    ///
    /// Unknown even types will raise an error.
    /// Unknown odd types are silently ignored.
    pub fn decode_with_known(data: &[u8], known_even: &[u64]) -> Result<Self, BoltError> {
        let stream = Self::decode(data)?;

        // Validate unknown even types
        for record in &stream.records {
            if record.tlv_type % 2 == 0 && !known_even.contains(&record.tlv_type) {
                return Err(BoltError::TlvUnknownEvenType(record.tlv_type));
            }
        }

        Ok(stream)
    }

    /// Get a record by type.
    pub fn get(&self, tlv_type: u64) -> Option<&[u8]> {
        self.records
            .iter()
            .find(|r| r.tlv_type == tlv_type)
            .map(|r| r.value.as_slice())
    }

    /// Get a mutable record by type.
    pub fn get_mut(&mut self, tlv_type: u64) -> Option<&mut Vec<u8>> {
        self.records
            .iter_mut()
            .find(|r| r.tlv_type == tlv_type)
            .map(|r| &mut r.value)
    }

    /// Check if a record exists.
    pub fn has(&self, tlv_type: u64) -> bool {
        self.records.iter().any(|r| r.tlv_type == tlv_type)
    }

    /// Get all records.
    pub fn records(&self) -> &[TlvRecord] {
        &self.records
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tlv_roundtrip() {
        let mut stream = TlvStream::new();
        stream.add(0, vec![0x01, 0x02]);
        stream.add(1, vec![0x03]);

        let encoded = stream.encode();
        let decoded = TlvStream::decode(&encoded).unwrap();
        assert_eq!(decoded, stream);
    }

    #[test]
    fn tlv_not_increasing() {
        // Type 1 then type 0 — violates ordering
        // type 1 (BigSize: 0x01), len 1 (u16: 0x0001), data 0xFF
        // type 0 (BigSize: 0x00), len 1 (u16: 0x0001), data 0xFF — FAIL
        let data = [
            0x01, 0x00, 0x01, 0xFF, // type 1, len 1, data 0xFF
            0x00, 0x00, 0x01, 0xFF, // type 0, len 1, data 0xFF — FAIL
        ];
        let result = TlvStream::decode(&data[..]);
        assert!(matches!(
            result,
            Err(BoltError::TlvNotIncreasing {
                previous: 1,
                current: 0
            })
        ));
    }

    #[test]
    fn tlv_unknown_even_rejected() {
        // Type 42 (even) unknown
        // type 42 (BigSize: 0x2A), len 1 (u16: 0x0001), value 0xFF
        let data = [
            0x2A, 0x00, 0x01, 0xFF, // type 42, len 1, value 0xFF
        ];
        let result = TlvStream::decode_with_known(&data[..], &[]);
        assert_eq!(result, Err(BoltError::TlvUnknownEvenType(42)));
    }

    #[test]
    fn tlv_unknown_odd_ignored() {
        // Type 43 (odd) unknown
        // type 43 (BigSize: 0x2B), len 1 (u16: 0x0001), value 0xFF
        let data = [
            0x2B, 0x00, 0x01, 0xFF, // type 43, len 1, value 0xFF
        ];
        let result = TlvStream::decode_with_known(&data[..], &[]);
        assert!(result.is_ok());
        let stream = result.unwrap();
        assert_eq!(stream.records.len(), 1);
    }

    #[test]
    fn tlv_length_overflow() {
        // Type 0, len 100, but only 2 bytes left
        // type 0 (BigSize: 0x00), len 100 (u16: 0x0064), but only 2 bytes follow
        let data = [0x00, 0x00, 0x64, 0xFF, 0xFF];
        let result = TlvStream::decode(&data[..]);
        assert_eq!(result, Err(BoltError::TlvLengthOverflow));
    }
}
