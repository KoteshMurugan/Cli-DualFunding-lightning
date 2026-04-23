//! BOLT 2 message codecs for interactive transaction construction.

// Existing messages (ported from SMITE)
pub mod tx_complete;
pub mod tx_abort;
pub mod tx_remove_input;
pub mod tx_remove_output;

// New messages (dual funding / interactive tx)
pub mod tx_ack_rbf;
pub mod tx_init_rbf;
pub mod tx_add_output;
pub mod tx_add_input;
pub mod tx_signatures;
pub mod accept_channel2;
pub mod open_channel2;

pub use tx_complete::TxComplete;
pub use tx_abort::TxAbort;
pub use tx_remove_input::TxRemoveInput;
pub use tx_remove_output::TxRemoveOutput;
pub use tx_ack_rbf::TxAckRbf;
pub use tx_init_rbf::TxInitRbf;
pub use tx_add_output::TxAddOutput;
pub use tx_add_input::TxAddInput;
pub use tx_signatures::TxSignatures;
pub use accept_channel2::AcceptChannel2;
pub use open_channel2::OpenChannel2;

pub mod msg_type {
    pub const OPEN_CHANNEL2: u16 = 64;
    pub const ACCEPT_CHANNEL2: u16 = 65;
    pub const TX_ADD_INPUT: u16 = 66;
    pub const TX_ADD_OUTPUT: u16 = 67;
    pub const TX_REMOVE_INPUT: u16 = 68;
    pub const TX_REMOVE_OUTPUT: u16 = 69;
    pub const TX_COMPLETE: u16 = 70;
    pub const TX_SIGNATURES: u16 = 71;
    pub const TX_INIT_RBF: u16 = 72;
    pub const TX_ACK_RBF: u16 = 73;
    pub const TX_ABORT: u16 = 74;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    OpenChannel2(OpenChannel2),
    AcceptChannel2(AcceptChannel2),
    TxAddInput(TxAddInput),
    TxAddOutput(TxAddOutput),
    TxRemoveInput(TxRemoveInput),
    TxRemoveOutput(TxRemoveOutput),
    TxComplete(TxComplete),
    TxSignatures(TxSignatures),
    TxInitRbf(TxInitRbf),
    TxAckRbf(TxAckRbf),
    TxAbort(TxAbort),
    Unknown { msg_type: u16, payload: Vec<u8> },
}

impl Message {
    /// Get the BOLT message type ID.
    #[must_use]
    pub fn msg_type(&self) -> u16 {
        match self {
            Self::OpenChannel2(_) => msg_type::OPEN_CHANNEL2,
            Self::AcceptChannel2(_) => msg_type::ACCEPT_CHANNEL2,
            Self::TxAddInput(_) => msg_type::TX_ADD_INPUT,
            Self::TxAddOutput(_) => msg_type::TX_ADD_OUTPUT,
            Self::TxRemoveInput(_) => msg_type::TX_REMOVE_INPUT,
            Self::TxRemoveOutput(_) => msg_type::TX_REMOVE_OUTPUT,
            Self::TxComplete(_) => msg_type::TX_COMPLETE,
            Self::TxSignatures(_) => msg_type::TX_SIGNATURES,
            Self::TxInitRbf(_) => msg_type::TX_INIT_RBF,
            Self::TxAckRbf(_) => msg_type::TX_ACK_RBF,
            Self::TxAbort(_) => msg_type::TX_ABORT,
            Self::Unknown { msg_type, .. } => *msg_type,
        }
    }

    /// Encode the message to wire format (with type prefix).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        use crate::wire::WireFormat;
        self.msg_type().write(&mut out);

        match self {
            Self::OpenChannel2(m) => out.extend(m.encode()),
            Self::AcceptChannel2(m) => out.extend(m.encode()),
            Self::TxAddInput(m) => out.extend(m.encode()),
            Self::TxAddOutput(m) => out.extend(m.encode()),
            Self::TxRemoveInput(m) => out.extend(m.encode()),
            Self::TxRemoveOutput(m) => out.extend(m.encode()),
            Self::TxComplete(m) => out.extend(m.encode()),
            Self::TxSignatures(m) => out.extend(m.encode()),
            Self::TxInitRbf(m) => out.extend(m.encode()),
            Self::TxAckRbf(m) => out.extend(m.encode()),
            Self::TxAbort(m) => out.extend(m.encode()),
            Self::Unknown { payload, .. } => out.extend_from_slice(payload),
        }
        out
    }

    /// Decode a message from wire format.
    pub fn decode(data: &[u8]) -> Result<Self, crate::error::BoltError> {
        use crate::error::BoltError;
        use crate::wire::WireFormat;

        if data.len() < 2 {
            return Err(BoltError::Truncated {
                expected: 2,
                actual: data.len(),
            });
        }

        let mut cursor = &data[..];
        let msg_type = u16::read(&mut cursor)?;
        let payload = cursor;

        match msg_type {
            msg_type::OPEN_CHANNEL2 => Ok(Self::OpenChannel2(OpenChannel2::decode(payload)?)),
            msg_type::ACCEPT_CHANNEL2 => Ok(Self::AcceptChannel2(AcceptChannel2::decode(payload)?)),
            msg_type::TX_ADD_INPUT => Ok(Self::TxAddInput(TxAddInput::decode(payload)?)),
            msg_type::TX_ADD_OUTPUT => Ok(Self::TxAddOutput(TxAddOutput::decode(payload)?)),
            msg_type::TX_REMOVE_INPUT => Ok(Self::TxRemoveInput(TxRemoveInput::decode(payload)?)),
            msg_type::TX_REMOVE_OUTPUT => Ok(Self::TxRemoveOutput(TxRemoveOutput::decode(payload)?)),
            msg_type::TX_COMPLETE => Ok(Self::TxComplete(TxComplete::decode(payload)?)),
            msg_type::TX_SIGNATURES => Ok(Self::TxSignatures(TxSignatures::decode(payload)?)),
            msg_type::TX_INIT_RBF => Ok(Self::TxInitRbf(TxInitRbf::decode(payload)?)),
            msg_type::TX_ACK_RBF => Ok(Self::TxAckRbf(TxAckRbf::decode(payload)?)),
            msg_type::TX_ABORT => Ok(Self::TxAbort(TxAbort::decode(payload)?)),
            _ if msg_type % 2 == 0 => Err(BoltError::UnknownEvenType(msg_type)),
            _ => Ok(Self::Unknown {
                msg_type,
                payload: payload.to_vec(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CHANNEL_ID_SIZE;

    #[test]
    fn tx_complete_roundtrip() {
        let msg = Message::TxComplete(TxComplete {
            channel_id: crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]),
        });
        let encoded = msg.encode();
        let decoded = Message::decode(&encoded).unwrap();
        assert_eq!(msg, decoded);
    }

    #[test]
    fn tx_abort_roundtrip() {
        let msg = Message::TxAbort(TxAbort::new(
            crate::types::ChannelId::new([0xAB; CHANNEL_ID_SIZE]),
            "test abort",
        ));
        let encoded = msg.encode();
        let decoded = Message::decode(&encoded).unwrap();
        assert_eq!(msg, decoded);
    }

    #[test]
    fn unknown_odd_type_allowed() {
        // Type 255 (odd) is unknown but should be allowed
        let data = vec![
            0x00, 0xFF, // type 255
            0x01, 0x02, 0x03, // payload
        ];
        let msg = Message::decode(&data).unwrap();
        assert!(matches!(msg, Message::Unknown { msg_type: 255, .. }));
    }

    #[test]
    fn unknown_even_type_rejected() {
        // Type 256 (even) is unknown and should be rejected
        let data = vec![
            0x01, 0x00, // type 256
            0x01, 0x02, 0x03, // payload
        ];
        let result = Message::decode(&data);
        assert!(result.is_err());
    }
}
