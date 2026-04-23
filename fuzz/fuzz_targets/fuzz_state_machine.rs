#![no_main]
use libfuzzer_sys::fuzz_target;
use lightning_dual_funding::{
    msgs::{TxAddInput, TxAddOutput, TxRemoveInput, TxRemoveOutput},
    state_machine::InitiatorSM,
    types::ChannelId,
};

/// Fuzz the initiator state machine with arbitrary sequences of operations.
///
/// The fuzzer controls: which operation to call, and which serial_id to use.
/// Goal: find any panic, overflow, or inconsistent state.
fuzz_target!(|data: &[u8]| {
    if data.len() < 2 {
        return;
    }

    let channel_id = ChannelId::new([0x42; 32]);
    let mut sm = InitiatorSM::new(channel_id);

    // Drive the SM through open → accept to reach NegotiatingTx
    let _ = sm.send_open_channel2();
    let accept = lightning_dual_funding::msgs::AcceptChannel2::decode(&data[..data.len().min(100)]);
    if let Ok(ref a) = accept {
        let _ = sm.recv_accept_channel2(a);
    } else {
        // Force into NegotiatingTx so we can fuzz the interesting part
        sm.state = lightning_dual_funding::state_machine::initiator::InitiatorState::NegotiatingTx;
    }

    // Replay each byte pair as an (operation, serial_id) command
    for chunk in data.chunks(9) {
        if chunk.is_empty() {
            break;
        }
        let op = chunk[0] % 10;
        // Build a u64 serial_id from up to 8 bytes
        let mut id_bytes = [0u8; 8];
        let payload = &chunk[1..];
        let copy_len = payload.len().min(8);
        id_bytes[..copy_len].copy_from_slice(&payload[..copy_len]);
        let serial_id = u64::from_le_bytes(id_bytes);

        match op {
            0 => {
                let msg = TxAddInput { channel_id, serial_id, prevtx: vec![], prevtx_vout: 0, sequence: 0xFFFFFFFD };
                let _ = sm.send_tx_add_input(&msg);
            }
            1 => {
                let msg = TxAddOutput { channel_id, serial_id, sats: 10_000, script: vec![] };
                let _ = sm.send_tx_add_output(&msg);
            }
            2 => {
                let msg = TxAddInput { channel_id, serial_id, prevtx: vec![], prevtx_vout: 0, sequence: 0xFFFFFFFD };
                let _ = sm.recv_tx_add_input(&msg);
            }
            3 => {
                let msg = TxAddOutput { channel_id, serial_id, sats: 10_000, script: vec![] };
                let _ = sm.recv_tx_add_output(&msg);
            }
            4 => {
                let msg = TxRemoveInput { channel_id, serial_id };
                let _ = sm.send_tx_remove_input(&msg);
            }
            5 => {
                let msg = TxRemoveInput { channel_id, serial_id };
                let _ = sm.recv_tx_remove_input(&msg);
            }
            6 => {
                let msg = TxRemoveOutput { channel_id, serial_id };
                let _ = sm.send_tx_remove_output(&msg);
            }
            7 => {
                let msg = TxRemoveOutput { channel_id, serial_id };
                let _ = sm.recv_tx_remove_output(&msg);
            }
            8 => { let _ = sm.send_tx_complete(); }
            9 => { let _ = sm.recv_tx_complete(); }
            _ => {}
        }
    }
});
