//! Lightning Network Dual Funding CLI - BOLT 2 interactive transaction construction

pub mod error;
pub mod types;
pub mod wire;
pub mod tlv;
pub mod msgs;
pub mod state_machine;
pub mod esplora;
pub mod wallet;
pub mod funding;

pub use error::BoltError;
pub use types::{ChannelId, BigSize, Txid};
pub use msgs::Message;
pub use state_machine::{InitiatorSM, ResponderSM, DualFundingSession};
pub use esplora::EsploraClient;
pub use wallet::PartyWallet;
pub use funding::{build_cooperative_close, sign_input_to_witness};
