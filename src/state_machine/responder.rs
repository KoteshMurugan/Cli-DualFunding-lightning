//! Responder state machine for dual funding channel negotiation.

use crate::types::ChannelId;
use crate::msgs::{OpenChannel2, AcceptChannel2, TxAddInput, TxAddOutput, TxRemoveInput, TxRemoveOutput, TxSignatures, TxInitRbf, TxAckRbf};

/// State of the responder in dual funding negotiation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponderState {
    /// Initial state before receiving open_channel2
    Idle,
    /// Received open_channel2, can send accept_channel2 or abort
    ReceivedOpen,
    /// Sent accept_channel2, now negotiating transaction inputs/outputs
    NegotiatingTx,
    /// Both sides sent tx_complete, waiting to send signatures first
    WaitingToSignFirst,
    /// Sent tx_signatures, waiting for counterparty signatures
    WaitingForCounterSigs,
    /// Received signatures from counterparty, channel funding complete
    Complete,
    /// Received tx_init_rbf, before sending tx_ack_rbf
    RbfReceived,
    /// Negotiation aborted
    Aborted,
}

/// Responder state machine for dual funding.
#[derive(Debug)]
pub struct ResponderSM {
    pub channel_id: ChannelId,
    pub state: ResponderState,
    /// Tracks serial IDs contributed by responder (must be odd)
    pub our_serial_ids: Vec<u64>,
    /// Tracks serial IDs from initiator (must be even)
    pub their_serial_ids: Vec<u64>,
    /// Whether responder has sent tx_complete
    pub we_sent_complete: bool,
    /// Whether initiator has sent tx_complete
    pub they_sent_complete: bool,
    /// Number of negotiation rounds
    pub round: u32,
}

impl ResponderSM {
    /// Create a new responder state machine.
    pub fn new(channel_id: ChannelId) -> Self {
        Self {
            channel_id,
            state: ResponderState::Idle,
            our_serial_ids: Vec::new(),
            their_serial_ids: Vec::new(),
            we_sent_complete: false,
            they_sent_complete: false,
            round: 0,
        }
    }

    /// Called when responder receives open_channel2 from initiator.
    pub fn recv_open_channel2(&mut self, _msg: &OpenChannel2) -> Result<(), String> {
        if self.state != ResponderState::Idle {
            return Err(format!(
                "Cannot receive open_channel2 in state {:?}",
                self.state
            ));
        }
        self.state = ResponderState::ReceivedOpen;
        Ok(())
    }

    /// Called when responder sends accept_channel2.
    pub fn send_accept_channel2(&mut self, _msg: &AcceptChannel2) -> Result<(), String> {
        if self.state != ResponderState::ReceivedOpen {
            return Err(format!(
                "Cannot send accept_channel2 in state {:?}",
                self.state
            ));
        }
        self.state = ResponderState::NegotiatingTx;
        Ok(())
    }

    /// Called when responder receives tx_add_input from initiator (must be even).
    pub fn recv_tx_add_input(&mut self, msg: &TxAddInput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!(
                "Cannot receive tx_add_input in state {:?}",
                self.state
            ));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator must use even serial_id, got {}",
                msg.serial_id
            ));
        }
        self.their_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset our complete flag
        Ok(())
    }

    /// Called when responder receives tx_add_output from initiator (must be even).
    pub fn recv_tx_add_output(&mut self, msg: &TxAddOutput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!(
                "Cannot receive tx_add_output in state {:?}",
                self.state
            ));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator must use even serial_id, got {}",
                msg.serial_id
            ));
        }
        self.their_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset our complete flag
        Ok(())
    }

    /// Called when responder sends tx_add_input (must have odd serial_id).
    pub fn send_tx_add_input(&mut self, msg: &TxAddInput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!("Cannot send tx_add_input in state {:?}", self.state));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder must use odd serial_id, got {}",
                msg.serial_id
            ));
        }
        self.our_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset our complete flag
        Ok(())
    }

    /// Called when responder sends tx_add_output (must have odd serial_id).
    pub fn send_tx_add_output(&mut self, msg: &TxAddOutput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!("Cannot send tx_add_output in state {:?}", self.state));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder must use odd serial_id, got {}",
                msg.serial_id
            ));
        }
        self.our_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset our complete flag
        Ok(())
    }

    /// Called when responder sends tx_remove_input (must have odd serial_id — own input).
    pub fn send_tx_remove_input(&mut self, msg: &TxRemoveInput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!("Cannot send tx_remove_input in state {:?}", self.state));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder can only remove its own (odd) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.our_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in our inputs/outputs", msg.serial_id))?;
        self.our_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when responder receives tx_remove_input from initiator (must be even).
    pub fn recv_tx_remove_input(&mut self, msg: &TxRemoveInput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!("Cannot receive tx_remove_input in state {:?}", self.state));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator can only remove its own (even) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.their_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in their inputs/outputs", msg.serial_id))?;
        self.their_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when responder sends tx_remove_output (must have odd serial_id — own output).
    pub fn send_tx_remove_output(&mut self, msg: &TxRemoveOutput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!("Cannot send tx_remove_output in state {:?}", self.state));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder can only remove its own (odd) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.our_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in our inputs/outputs", msg.serial_id))?;
        self.our_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when responder receives tx_remove_output from initiator (must be even).
    pub fn recv_tx_remove_output(&mut self, msg: &TxRemoveOutput) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!("Cannot receive tx_remove_output in state {:?}", self.state));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator can only remove its own (even) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.their_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in their inputs/outputs", msg.serial_id))?;
        self.their_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when responder receives tx_complete from initiator.
    pub fn recv_tx_complete(&mut self) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!(
                "Cannot receive tx_complete in state {:?}",
                self.state
            ));
        }
        self.they_sent_complete = true;

        // If both have sent, responder must sign first
        if self.we_sent_complete {
            self.state = ResponderState::WaitingToSignFirst;
            self.round += 1;
        }
        Ok(())
    }

    /// Called when responder sends tx_complete.
    pub fn send_tx_complete(&mut self) -> Result<(), String> {
        if self.state != ResponderState::NegotiatingTx {
            return Err(format!("Cannot send tx_complete in state {:?}", self.state));
        }
        self.we_sent_complete = true;

        // If both have sent, responder must sign first
        if self.they_sent_complete {
            self.state = ResponderState::WaitingToSignFirst;
            self.round += 1;
        }
        Ok(())
    }

    /// Called when responder sends tx_signatures (responder signs first).
    pub fn send_tx_signatures(&mut self, _msg: &TxSignatures) -> Result<(), String> {
        if self.state != ResponderState::WaitingToSignFirst {
            return Err(format!(
                "Cannot send tx_signatures in state {:?}",
                self.state
            ));
        }
        self.state = ResponderState::WaitingForCounterSigs;
        Ok(())
    }

    /// Called when responder receives tx_signatures from initiator.
    pub fn recv_tx_signatures(&mut self, _msg: &TxSignatures) -> Result<(), String> {
        if self.state != ResponderState::WaitingForCounterSigs {
            return Err(format!(
                "Cannot receive tx_signatures in state {:?}",
                self.state
            ));
        }
        self.state = ResponderState::Complete;
        Ok(())
    }

    /// Called when responder receives tx_init_rbf from initiator.
    /// Valid only from Complete state. Clears serial IDs for fresh negotiation.
    pub fn recv_tx_init_rbf(&mut self, _msg: &TxInitRbf) -> Result<(), String> {
        if self.state != ResponderState::Complete {
            return Err(format!(
                "Cannot receive tx_init_rbf in state {:?} (must be Complete)",
                self.state
            ));
        }
        // BOLT 2: fresh serial IDs per negotiation round
        self.our_serial_ids.clear();
        self.their_serial_ids.clear();
        self.we_sent_complete = false;
        self.they_sent_complete = false;
        self.state = ResponderState::RbfReceived;
        Ok(())
    }

    /// Called when responder sends tx_ack_rbf.
    /// Transitions back to NegotiatingTx for a new round of input/output exchange.
    pub fn send_tx_ack_rbf(&mut self, _msg: &TxAckRbf) -> Result<(), String> {
        if self.state != ResponderState::RbfReceived {
            return Err(format!(
                "Cannot send tx_ack_rbf in state {:?} (must be RbfReceived)",
                self.state
            ));
        }
        self.round += 1;
        self.state = ResponderState::NegotiatingTx;
        Ok(())
    }

    /// Called when responder receives tx_abort from initiator.
    pub fn recv_tx_abort(&mut self) -> Result<(), String> {
        self.state = ResponderState::Aborted;
        Ok(())
    }

    /// Called when responder sends tx_abort.
    pub fn send_tx_abort(&mut self) -> Result<(), String> {
        self.state = ResponderState::Aborted;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CHANNEL_ID_SIZE;

    #[test]
    fn new_sm_starts_idle() {
        let sm = ResponderSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        assert_eq!(sm.state, ResponderState::Idle);
        assert!(!sm.we_sent_complete);
        assert!(!sm.they_sent_complete);
    }

    #[test]
    fn odd_serial_id_validation() {
        let mut sm = ResponderSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = ResponderState::NegotiatingTx;

        let msg_odd = TxAddInput {
            channel_id: sm.channel_id,
            serial_id: 43, // odd
            prevtx: vec![],
            prevtx_vout: 0,
            sequence: 0xFFFFFFFD,
        };

        let msg_even = TxAddInput {
            channel_id: sm.channel_id,
            serial_id: 42, // even
            prevtx: vec![],
            prevtx_vout: 0,
            sequence: 0xFFFFFFFD,
        };

        assert!(sm.send_tx_add_input(&msg_odd).is_ok());
        assert!(sm.send_tx_add_input(&msg_even).is_err());
    }

    #[test]
    fn responder_signs_first() {
        let mut sm = ResponderSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = ResponderState::NegotiatingTx;

        // Responder sends complete
        assert!(sm.send_tx_complete().is_ok());
        assert_eq!(sm.state, ResponderState::NegotiatingTx); // Still negotiating

        // Initiator sends complete
        assert!(sm.recv_tx_complete().is_ok());
        assert_eq!(sm.state, ResponderState::WaitingToSignFirst); // Responder signs first
    }

    #[test]
    fn remove_own_input_succeeds() {
        let mut sm = ResponderSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = ResponderState::NegotiatingTx;

        // Add an odd input first
        let add = TxAddInput { channel_id: sm.channel_id, serial_id: 9, prevtx: vec![], prevtx_vout: 0, sequence: 0xFFFFFFFD };
        sm.send_tx_add_input(&add).unwrap();
        assert!(sm.our_serial_ids.contains(&9));

        // Remove it
        let rm = TxRemoveInput { channel_id: sm.channel_id, serial_id: 9 };
        assert!(sm.send_tx_remove_input(&rm).is_ok());
        assert!(!sm.our_serial_ids.contains(&9));
    }

    #[test]
    fn remove_counterparty_input_via_recv() {
        let mut sm = ResponderSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = ResponderState::NegotiatingTx;

        // Initiator added even input
        let add = TxAddInput { channel_id: sm.channel_id, serial_id: 8, prevtx: vec![], prevtx_vout: 0, sequence: 0xFFFFFFFD };
        sm.recv_tx_add_input(&add).unwrap();
        assert!(sm.their_serial_ids.contains(&8));

        // Initiator removes it
        let rm = TxRemoveInput { channel_id: sm.channel_id, serial_id: 8 };
        assert!(sm.recv_tx_remove_input(&rm).is_ok());
        assert!(!sm.their_serial_ids.contains(&8));
    }

    #[test]
    fn remove_wrong_parity_fails() {
        let mut sm = ResponderSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = ResponderState::NegotiatingTx;

        // Responder tries to remove an even serial_id (belongs to initiator)
        let rm = TxRemoveInput { channel_id: sm.channel_id, serial_id: 8 };
        assert!(sm.send_tx_remove_input(&rm).is_err());
    }
}
