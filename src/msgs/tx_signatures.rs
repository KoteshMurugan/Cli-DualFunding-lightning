//! BOLT 2 `tx_signatures` message.

use crate::error::BoltError;
use crate::types::{ChannelId, Txid};
use crate::wire::WireFormat;

/// A witness is a list of items (signatures, pubkeys, etc).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    pub items: Vec<Vec<u8>>,
}

impl Witness {
    /// Encode witness with custom nested format.
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        (self.items.len() as u16).write(&mut out);
        for item in &self.items {
            (item.len() as u16).write(&mut out);
            out.extend_from_slice(item);
        }
        out
    }

    /// Decode witness from cursor, advancing it past the witness.
    fn decode(cursor: &mut &[u8]) -> Result<Self, BoltError> {
        let num_items = u16::read(cursor)? as usize;
        let mut items = Vec::with_capacity(num_items);

        for _ in 0..num_items {
            let item_len = u16::read(cursor)? as usize;
            if cursor.len() < item_len {
                return Err(BoltError::Truncated {
                    expected: item_len,
                    actual: cursor.len(),
                });
            }
            let item = cursor[..item_len].to_vec();
            *cursor = &cursor[item_len..];
            items.push(item);
        }

        Ok(Witness { items })
    }
}

/// BOLT 2 `tx_signatures` message (type 71).
///
/// Sent after tx_complete to provide signatures for the negotiated transaction.
/// The peer with the lexicographically lower transaction ID sends signatures first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxSignatures {
    /// The channel ID.
    pub channel_id: ChannelId,
    /// The transaction ID being signed.
    pub txid: Txid,
    /// Witnesses for each input in the transaction.
    pub witnesses: Vec<Witness>,
}

impl TxSignatures {
    /// Encodes to wire format (without message type prefix).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.channel_id.write(&mut out);
        self.txid.write(&mut out);

        // Encode witness count (u16)
        (self.witnesses.len() as u16).write(&mut out);

        // Encode each witness
        for witness in &self.witnesses {
            out.extend(witness.encode());
        }

        out
    }

    /// Decodes from wire format (without message type prefix).
    ///
    /// # Errors
    ///
    /// Returns `Truncated` if the payload is too short.
    pub fn decode(payload: &[u8]) -> Result<Self, BoltError> {
        let mut cursor = payload;
        let channel_id = ChannelId::read(&mut cursor)?;
        let txid = Txid::read(&mut cursor)?;

        let num_witnesses = u16::read(&mut cursor)? as usize;
        let mut witnesses = Vec::with_capacity(num_witnesses);

        for _ in 0..num_witnesses {
            let witness = Witness::decode(&mut cursor)?;
            witnesses.push(witness);
        }

        Ok(Self {
            channel_id,
            txid,
            witnesses,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CHANNEL_ID_SIZE;

    #[test]
    fn encode_fixed_field_size() {
        let msg = TxSignatures {
            channel_id: ChannelId::new([0x42; CHANNEL_ID_SIZE]),
            txid: Txid::new([0xAB; 32]),
            witnesses: vec![],
        };
        let encoded = msg.encode();
        // channel_id(32) + txid(32) + num_witnesses(2) = 66
        assert_eq!(encoded.len(), 66);
    }

    #[test]
    fn roundtrip_no_witnesses() {
        let original = TxSignatures {
            channel_id: ChannelId::new([0xab; CHANNEL_ID_SIZE]),
            txid: Txid::new([0xCD; 32]),
            witnesses: vec![],
        };
        let encoded = original.encode();
        let decoded = TxSignatures::decode(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn roundtrip_single_witness() {
        let witness = Witness {
            items: vec![
                vec![0x47], // signature length indicator (71 bytes)
                vec![0x30, 0x44, 0x02, 0x20], // DER signature start
            ],
        };
        let original = TxSignatures {
            channel_id: ChannelId::new([0xef; CHANNEL_ID_SIZE]),
            txid: Txid::new([0x11; 32]),
            witnesses: vec![witness],
        };
        let encoded = original.encode();
        let decoded = TxSignatures::decode(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn roundtrip_multiple_witnesses() {
        let witnesses = vec![
            Witness {
                items: vec![vec![0xFF; 72], vec![0xAA; 33]],
            },
            Witness {
                items: vec![vec![0xBB; 71]],
            },
            Witness {
                items: vec![],
            },
        ];
        let original = TxSignatures {
            channel_id: ChannelId::new([0x22; CHANNEL_ID_SIZE]),
            txid: Txid::new([0x33; 32]),
            witnesses,
        };
        let encoded = original.encode();
        let decoded = TxSignatures::decode(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn decode_truncated_channel_id() {
        assert_eq!(
            TxSignatures::decode(&[0x00; 20]),
            Err(BoltError::Truncated {
                expected: CHANNEL_ID_SIZE,
                actual: 20
            })
        );
    }

    #[test]
    fn decode_truncated_txid() {
        let mut data = vec![0xaa; CHANNEL_ID_SIZE];
        data.extend_from_slice(&[0x00; 20]); // only 20 bytes of txid
        assert_eq!(
            TxSignatures::decode(&data),
            Err(BoltError::Truncated {
                expected: 32,
                actual: 20
            })
        );
    }

    #[test]
    fn decode_empty() {
        assert_eq!(
            TxSignatures::decode(&[]),
            Err(BoltError::Truncated {
                expected: CHANNEL_ID_SIZE,
                actual: 0
            })
        );
    }

    #[test]
    fn witness_encode_decode() {
        let original = Witness {
            items: vec![vec![0x01, 0x02], vec![0x03, 0x04, 0x05]],
        };
        let encoded = original.encode();
        let mut cursor = encoded.as_slice();
        let decoded = Witness::decode(&mut cursor).unwrap();
        assert_eq!(original, decoded);
        assert!(cursor.is_empty());
    }
}
