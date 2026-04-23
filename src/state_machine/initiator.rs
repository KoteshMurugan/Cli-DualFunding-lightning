//! Initiator state machine for dual funding channel negotiation.

use crate::types::ChannelId;
use crate::msgs::{
    AcceptChannel2, TxAddInput, TxAddOutput, TxRemoveInput, TxRemoveOutput,
    TxSignatures, TxInitRbf, TxAckRbf,
};

/// State of the initiator in dual funding negotiation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitiatorState {
    /// Initial state before sending open_channel2
    Idle,
    /// Sent open_channel2, waiting for accept_channel2
    WaitingForAccept,
    /// Received accept_channel2, now negotiating transaction inputs/outputs
    NegotiatingTx,
    /// Both sides sent tx_complete, waiting for counterparty signatures
    WaitingForSigs,
    /// Received signatures from counterparty, channel funding complete
    Complete,
    /// Sent tx_init_rbf, waiting for tx_ack_rbf from responder
    RbfPending,
    /// Negotiation aborted
    Aborted,
}

/// Initiator state machine for dual funding.
#[derive(Debug)]
pub struct InitiatorSM {
    pub channel_id: ChannelId,
    pub state: InitiatorState,
    /// Tracks serial IDs contributed by initiator (must be even)
    pub our_serial_ids: Vec<u64>,
    /// Tracks serial IDs from responder (must be odd)
    pub their_serial_ids: Vec<u64>,
    /// Whether initiator has sent tx_complete
    pub we_sent_complete: bool,
    /// Whether responder has sent tx_complete
    pub they_sent_complete: bool,
    /// Number of negotiation rounds (increments on tx_complete pairs)
    pub round: u32,
}

impl InitiatorSM {
    /// Create a new initiator state machine.
    pub fn new(channel_id: ChannelId) -> Self {
        Self {
            channel_id,
            state: InitiatorState::Idle,
            our_serial_ids: Vec::new(),
            their_serial_ids: Vec::new(),
            we_sent_complete: false,
            they_sent_complete: false,
            round: 0,
        }
    }

    /// Called when initiator sends open_channel2.
    pub fn send_open_channel2(&mut self) -> Result<(), String> {
        if self.state != InitiatorState::Idle {
            return Err(format!("Cannot send open_channel2 in state {:?}", self.state));
        }
        self.state = InitiatorState::WaitingForAccept;
        Ok(())
    }

    /// Called when initiator receives accept_channel2.
    pub fn recv_accept_channel2(&mut self, _msg: &AcceptChannel2) -> Result<(), String> {
        if self.state != InitiatorState::WaitingForAccept {
            return Err(format!(
                "Cannot receive accept_channel2 in state {:?}",
                self.state
            ));
        }
        self.state = InitiatorState::NegotiatingTx;
        Ok(())
    }

    /// Called when initiator sends tx_add_input (must have even serial_id).
    pub fn send_tx_add_input(&mut self, msg: &TxAddInput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!("Cannot send tx_add_input in state {:?}", self.state));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator must use even serial_id, got {}",
                msg.serial_id
            ));
        }
        self.our_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset complete flag
        Ok(())
    }

    /// Called when initiator sends tx_add_output (must have even serial_id).
    pub fn send_tx_add_output(&mut self, msg: &TxAddOutput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!("Cannot send tx_add_output in state {:?}", self.state));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator must use even serial_id, got {}",
                msg.serial_id
            ));
        }
        self.our_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset complete flag
        Ok(())
    }

    /// Called when initiator receives tx_add_input from responder (must be odd).
    pub fn recv_tx_add_input(&mut self, msg: &TxAddInput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!(
                "Cannot receive tx_add_input in state {:?}",
                self.state
            ));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder must use odd serial_id, got {}",
                msg.serial_id
            ));
        }
        self.their_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset our complete flag
        Ok(())
    }

    /// Called when initiator receives tx_add_output from responder (must be odd).
    pub fn recv_tx_add_output(&mut self, msg: &TxAddOutput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!(
                "Cannot receive tx_add_output in state {:?}",
                self.state
            ));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder must use odd serial_id, got {}",
                msg.serial_id
            ));
        }
        self.their_serial_ids.push(msg.serial_id);
        self.we_sent_complete = false; // Reset our complete flag
        Ok(())
    }

    /// Called when initiator sends tx_remove_input (must have even serial_id — own input).
    pub fn send_tx_remove_input(&mut self, msg: &TxRemoveInput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!("Cannot send tx_remove_input in state {:?}", self.state));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator can only remove its own (even) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.our_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in our inputs/outputs", msg.serial_id))?;
        self.our_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when initiator receives tx_remove_input from responder (must be odd).
    pub fn recv_tx_remove_input(&mut self, msg: &TxRemoveInput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!("Cannot receive tx_remove_input in state {:?}", self.state));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder can only remove its own (odd) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.their_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in their inputs/outputs", msg.serial_id))?;
        self.their_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when initiator sends tx_remove_output (must have even serial_id — own output).
    pub fn send_tx_remove_output(&mut self, msg: &TxRemoveOutput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!("Cannot send tx_remove_output in state {:?}", self.state));
        }
        if msg.serial_id % 2 != 0 {
            return Err(format!(
                "Initiator can only remove its own (even) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.our_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in our inputs/outputs", msg.serial_id))?;
        self.our_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when initiator receives tx_remove_output from responder (must be odd).
    pub fn recv_tx_remove_output(&mut self, msg: &TxRemoveOutput) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!("Cannot receive tx_remove_output in state {:?}", self.state));
        }
        if msg.serial_id % 2 == 0 {
            return Err(format!(
                "Responder can only remove its own (odd) serial_ids, got {}",
                msg.serial_id
            ));
        }
        let pos = self.their_serial_ids.iter().position(|&s| s == msg.serial_id)
            .ok_or_else(|| format!("serial_id {} not found in their inputs/outputs", msg.serial_id))?;
        self.their_serial_ids.remove(pos);
        self.we_sent_complete = false;
        Ok(())
    }

    /// Called when initiator sends tx_complete.
    pub fn send_tx_complete(&mut self) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!("Cannot send tx_complete in state {:?}", self.state));
        }
        self.we_sent_complete = true;

        // If both sides have sent tx_complete, move to WaitingForSigs
        if self.they_sent_complete {
            self.state = InitiatorState::WaitingForSigs;
            self.round += 1;
        }
        Ok(())
    }

    /// Called when initiator receives tx_complete from responder.
    pub fn recv_tx_complete(&mut self) -> Result<(), String> {
        if self.state != InitiatorState::NegotiatingTx {
            return Err(format!(
                "Cannot receive tx_complete in state {:?}",
                self.state
            ));
        }
        self.they_sent_complete = true;

        // If both sides have sent tx_complete, move to WaitingForSigs
        if self.we_sent_complete {
            self.state = InitiatorState::WaitingForSigs;
            self.round += 1;
        }
        Ok(())
    }

    /// Called when initiator receives tx_signatures from responder.
    pub fn recv_tx_signatures(&mut self, _msg: &TxSignatures) -> Result<(), String> {
        if self.state != InitiatorState::WaitingForSigs {
            return Err(format!(
                "Cannot receive tx_signatures in state {:?}",
                self.state
            ));
        }
        // Responder sends signatures first (per BOLT 2)
        Ok(())
    }

    /// Called when initiator sends tx_signatures.
    pub fn send_tx_signatures(&mut self, _msg: &TxSignatures) -> Result<(), String> {
        if self.state != InitiatorState::WaitingForSigs {
            return Err(format!(
                "Cannot send tx_signatures in state {:?}",
                self.state
            ));
        }
        self.state = InitiatorState::Complete;
        Ok(())
    }

    /// Called when initiator sends tx_init_rbf (fee bump request).
    /// Valid only from Complete state. Clears serial IDs for fresh negotiation.
    pub fn send_tx_init_rbf(&mut self, _msg: &TxInitRbf) -> Result<(), String> {
        if self.state != InitiatorState::Complete {
            return Err(format!(
                "Cannot send tx_init_rbf in state {:?} (must be Complete)",
                self.state
            ));
        }
        // BOLT 2: fresh serial IDs per negotiation round
        self.our_serial_ids.clear();
        self.their_serial_ids.clear();
        self.we_sent_complete = false;
        self.they_sent_complete = false;
        self.state = InitiatorState::RbfPending;
        Ok(())
    }

    /// Called when initiator receives tx_ack_rbf from responder.
    /// Transitions back to NegotiatingTx for a new round of input/output exchange.
    pub fn recv_tx_ack_rbf(&mut self, _msg: &TxAckRbf) -> Result<(), String> {
        if self.state != InitiatorState::RbfPending {
            return Err(format!(
                "Cannot receive tx_ack_rbf in state {:?} (must be RbfPending)",
                self.state
            ));
        }
        self.round += 1;
        self.state = InitiatorState::NegotiatingTx;
        Ok(())
    }

    /// Called when initiator receives tx_abort.
    pub fn recv_tx_abort(&mut self) -> Result<(), String> {
        self.state = InitiatorState::Aborted;
        Ok(())
    }

    /// Called when initiator sends tx_abort.
    pub fn send_tx_abort(&mut self) -> Result<(), String> {
        self.state = InitiatorState::Aborted;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CHANNEL_ID_SIZE;

    #[test]
    fn new_sm_starts_idle() {
        let sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        assert_eq!(sm.state, InitiatorState::Idle);
        assert!(!sm.we_sent_complete);
        assert!(!sm.they_sent_complete);
    }

    #[test]
    fn send_open_channel2_transitions() {
        let mut sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        assert!(sm.send_open_channel2().is_ok());
        assert_eq!(sm.state, InitiatorState::WaitingForAccept);
    }

    #[test]
    fn even_serial_id_validation() {
        let mut sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = InitiatorState::NegotiatingTx;

        let msg_even = TxAddInput {
            channel_id: sm.channel_id,
            serial_id: 42, // even
            prevtx: vec![],
            prevtx_vout: 0,
            sequence: 0xFFFFFFFD,
        };

        let msg_odd = TxAddInput {
            channel_id: sm.channel_id,
            serial_id: 43, // odd
            prevtx: vec![],
            prevtx_vout: 0,
            sequence: 0xFFFFFFFD,
        };

        assert!(sm.send_tx_add_input(&msg_even).is_ok());
        assert!(sm.send_tx_add_input(&msg_odd).is_err());
    }

    #[test]
    fn double_tx_complete() {
        let mut sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = InitiatorState::NegotiatingTx;

        // Initiator sends complete
        assert!(sm.send_tx_complete().is_ok());
        assert_eq!(sm.state, InitiatorState::NegotiatingTx); // Still negotiating

        // Responder sends complete
        assert!(sm.recv_tx_complete().is_ok());
        assert_eq!(sm.state, InitiatorState::WaitingForSigs); // Now waiting for sigs
    }

    #[test]
    fn remove_own_input_succeeds() {
        let mut sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = InitiatorState::NegotiatingTx;

        // Add an input first
        let add = TxAddInput { channel_id: sm.channel_id, serial_id: 10, prevtx: vec![], prevtx_vout: 0, sequence: 0xFFFFFFFD };
        sm.send_tx_add_input(&add).unwrap();
        assert!(sm.our_serial_ids.contains(&10));

        // Remove it
        let rm = TxRemoveInput { channel_id: sm.channel_id, serial_id: 10 };
        assert!(sm.send_tx_remove_input(&rm).is_ok());
        assert!(!sm.our_serial_ids.contains(&10));
    }

    #[test]
    fn remove_nonexistent_input_fails() {
        let mut sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = InitiatorState::NegotiatingTx;
        let rm = TxRemoveInput { channel_id: sm.channel_id, serial_id: 44 };
        assert!(sm.send_tx_remove_input(&rm).is_err());
    }

    #[test]
    fn remove_counterparty_input_via_recv() {
        let mut sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = InitiatorState::NegotiatingTx;

        // Responder added input with serial_id 7 (odd)
        let add = TxAddInput { channel_id: sm.channel_id, serial_id: 7, prevtx: vec![], prevtx_vout: 0, sequence: 0xFFFFFFFD };
        sm.recv_tx_add_input(&add).unwrap();
        assert!(sm.their_serial_ids.contains(&7));

        // Responder removes it
        let rm = TxRemoveInput { channel_id: sm.channel_id, serial_id: 7 };
        assert!(sm.recv_tx_remove_input(&rm).is_ok());
        assert!(!sm.their_serial_ids.contains(&7));
    }

    #[test]
    fn remove_wrong_parity_fails() {
        let mut sm = InitiatorSM::new(crate::types::ChannelId::new([0x42; CHANNEL_ID_SIZE]));
        sm.state = InitiatorState::NegotiatingTx;

        // Initiator tries to remove an odd serial_id (belongs to responder)
        let rm = TxRemoveInput { channel_id: sm.channel_id, serial_id: 7 };
        assert!(sm.send_tx_remove_input(&rm).is_err());
    }
}
