#![no_main]
use libfuzzer_sys::fuzz_target;
use lightning_dual_funding::msgs::Message;

fuzz_target!(|data: &[u8]| {
    // Feed raw bytes into every message decoder — must never panic
    let _ = Message::decode(data);
});
