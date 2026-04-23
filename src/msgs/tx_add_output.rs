//! BOLT 2 `tx_add_output` message.

use crate::error::BoltError;
use crate::types::ChannelId;
use crate::wire::WireFormat;

/// BOLT 2 `tx_add_output` message (type 67).
///
/// Sent during interactive transaction construction to add an output to the
/// transaction being negotiated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxAddOutput {
    /// The channel ID.
    pub channel_id: ChannelId,
    /// A unique serial ID for this output. Must be odd for non-initiator,
    /// even for initiator.
    pub serial_id: u64,
    /// The satoshi amount for this output.
    pub sats: u64,
    /// The scriptPubKey for this output.
    pub script: Vec<u8>,
}

impl TxAddOutput {
    /// Encodes to wire format (without message type prefix).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.channel_id.write(&mut out);
        self.serial_id.write(&mut out);
        self.sats.write(&mut out);
        self.script.write(&mut out);
        out
    }

    /// Decodes from wire format (without message type prefix).
    ///
    /// # Errors
    ///
    /// Returns `Truncated` if the payload is too short for any fixed field.
    pub fn decode(payload: &[u8]) -> Result<Self, BoltError> {
        let mut cursor = payload;
        let channel_id = ChannelId::read(&mut cursor)?;
        let serial_id = u64::read(&mut cursor)?;
        let sats = u64::read(&mut cursor)?;
        let script = Vec::<u8>::read(&mut cursor)?;

        Ok(Self {
            channel_id,
            serial_id,
            sats,
            script,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CHANNEL_ID_SIZE;

    #[test]
    fn encode_fixed_field_size() {
        let msg = TxAddOutput {
            channel_id: ChannelId::new([0x42; CHANNEL_ID_SIZE]),
            serial_id: 0,
            sats: 100000,
            script: vec![0x00, 0x14], // P2WPKH script prefix
        };
        let encoded = msg.encode();
        // channel_id(32) + serial_id(8) + sats(8) + script_len(2) + script(2) = 52
        assert_eq!(encoded.len(), 52);
    }

    #[test]
    fn roundtrip() {
        let original = TxAddOutput {
            channel_id: ChannelId::new([0xab; CHANNEL_ID_SIZE]),
            serial_id: 42,
            sats: 50000,
            script: vec![0x00, 0x14, 0xaa, 0xbb, 0xcc],
        };
        let encoded = original.encode();
        let decoded = TxAddOutput::decode(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn roundtrip_empty_script() {
        let original = TxAddOutput {
            channel_id: ChannelId::new([0xcd; CHANNEL_ID_SIZE]),
            serial_id: 1,
            sats: 0,
            script: Vec::new(),
        };
        let encoded = original.encode();
        let decoded = TxAddOutput::decode(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn decode_truncated_channel_id() {
        assert_eq!(
            TxAddOutput::decode(&[0x00; 20]),
            Err(BoltError::Truncated {
                expected: CHANNEL_ID_SIZE,
                actual: 20
            })
        );
    }

    #[test]
    fn decode_truncated_serial_id() {
        let mut data = vec![0xaa; CHANNEL_ID_SIZE];
        data.extend_from_slice(&[0x00; 4]); // only 4 bytes of serial_id
        assert_eq!(
            TxAddOutput::decode(&data),
            Err(BoltError::Truncated {
                expected: 8,
                actual: 4
            })
        );
    }

    #[test]
    fn decode_truncated_sats() {
        let mut data = vec![0xaa; CHANNEL_ID_SIZE];
        data.extend_from_slice(&[0x00; 8]); // full serial_id
        data.extend_from_slice(&[0x00; 4]); // only 4 bytes of sats
        assert_eq!(
            TxAddOutput::decode(&data),
            Err(BoltError::Truncated {
                expected: 8,
                actual: 4
            })
        );
    }

    #[test]
    fn decode_empty() {
        assert_eq!(
            TxAddOutput::decode(&[]),
            Err(BoltError::Truncated {
                expected: CHANNEL_ID_SIZE,
                actual: 0
            })
        );
    }
}
