//! BOLT 2 `open_channel2` message.

use crate::error::BoltError;
use crate::tlv::TlvStream;
use crate::types::ChannelId;
use crate::wire::WireFormat;
use secp256k1::PublicKey;

const CHAIN_HASH_SIZE: usize = 32;
const TLV_UPFRONT_SHUTDOWN_SCRIPT: u64 = 0;
const TLV_CHANNEL_TYPE: u64 = 1;
const TLV_REQUIRE_CONFIRMED_INPUTS: u64 = 2;

/// BOLT 2 `open_channel2` message (type 64).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenChannel2 {
    pub chain_hash: [u8; CHAIN_HASH_SIZE],
    pub temporary_channel_id: ChannelId,
    pub funding_feerate_perkw: u32,
    pub commitment_feerate_perkw: u32,
    pub funding_satoshis: u64,
    pub dust_limit_satoshis: u64,
    pub max_htlc_value_in_flight_msat: u64,
    pub htlc_minimum_msat: u64,
    pub to_self_delay: u16,
    pub max_accepted_htlcs: u16,
    pub locktime: u32,
    pub funding_pubkey: PublicKey,
    pub revocation_basepoint: PublicKey,
    pub payment_basepoint: PublicKey,
    pub delayed_payment_basepoint: PublicKey,
    pub htlc_basepoint: PublicKey,
    pub first_per_commitment_point: PublicKey,
    pub second_per_commitment_point: PublicKey,
    pub channel_flags: u8,
    pub tlvs: OpenChannel2Tlvs,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenChannel2Tlvs {
    pub upfront_shutdown_script: Option<Vec<u8>>,
    pub channel_type: Option<Vec<u8>>,
    pub require_confirmed_inputs: bool,
}

impl OpenChannel2Tlvs {
    fn from_stream(stream: &TlvStream) -> Self {
        let upfront_shutdown_script = stream.get(TLV_UPFRONT_SHUTDOWN_SCRIPT).map(|v| v.to_vec());
        let channel_type = stream.get(TLV_CHANNEL_TYPE).map(|v| v.to_vec());
        let require_confirmed_inputs = stream.has(TLV_REQUIRE_CONFIRMED_INPUTS);

        Self {
            upfront_shutdown_script,
            channel_type,
            require_confirmed_inputs,
        }
    }
}

impl OpenChannel2 {
    /// Encodes to wire format (without message type prefix).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.chain_hash.write(&mut out);
        self.temporary_channel_id.write(&mut out);
        self.funding_feerate_perkw.write(&mut out);
        self.commitment_feerate_perkw.write(&mut out);
        self.funding_satoshis.write(&mut out);
        self.dust_limit_satoshis.write(&mut out);
        self.max_htlc_value_in_flight_msat.write(&mut out);
        self.htlc_minimum_msat.write(&mut out);
        self.to_self_delay.write(&mut out);
        self.max_accepted_htlcs.write(&mut out);
        self.locktime.write(&mut out);
        self.funding_pubkey.write(&mut out);
        self.revocation_basepoint.write(&mut out);
        self.payment_basepoint.write(&mut out);
        self.delayed_payment_basepoint.write(&mut out);
        self.htlc_basepoint.write(&mut out);
        self.first_per_commitment_point.write(&mut out);
        self.second_per_commitment_point.write(&mut out);
        self.channel_flags.write(&mut out);

        let mut tlv_stream = TlvStream::new();
        if let Some(upfront_shutdown_script) = &self.tlvs.upfront_shutdown_script {
            tlv_stream.add(TLV_UPFRONT_SHUTDOWN_SCRIPT, upfront_shutdown_script.clone());
        }
        if let Some(channel_type) = &self.tlvs.channel_type {
            tlv_stream.add(TLV_CHANNEL_TYPE, channel_type.clone());
        }
        if self.tlvs.require_confirmed_inputs {
            tlv_stream.add(TLV_REQUIRE_CONFIRMED_INPUTS, vec![]);
        }
        out.extend(tlv_stream.encode());
        out
    }

    /// Decodes from wire format (without message type prefix).
    pub fn decode(payload: &[u8]) -> Result<Self, BoltError> {
        let mut cursor = payload;

        let chain_hash = WireFormat::read(&mut cursor)?;
        let temporary_channel_id = WireFormat::read(&mut cursor)?;
        let funding_feerate_perkw = WireFormat::read(&mut cursor)?;
        let commitment_feerate_perkw = WireFormat::read(&mut cursor)?;
        let funding_satoshis = WireFormat::read(&mut cursor)?;
        let dust_limit_satoshis = WireFormat::read(&mut cursor)?;
        let max_htlc_value_in_flight_msat = WireFormat::read(&mut cursor)?;
        let htlc_minimum_msat = WireFormat::read(&mut cursor)?;
        let to_self_delay = WireFormat::read(&mut cursor)?;
        let max_accepted_htlcs = WireFormat::read(&mut cursor)?;
        let locktime = WireFormat::read(&mut cursor)?;
        let funding_pubkey = WireFormat::read(&mut cursor)?;
        let revocation_basepoint = WireFormat::read(&mut cursor)?;
        let payment_basepoint = WireFormat::read(&mut cursor)?;
        let delayed_payment_basepoint = WireFormat::read(&mut cursor)?;
        let htlc_basepoint = WireFormat::read(&mut cursor)?;
        let first_per_commitment_point = WireFormat::read(&mut cursor)?;
        let second_per_commitment_point = WireFormat::read(&mut cursor)?;
        let channel_flags = WireFormat::read(&mut cursor)?;

        let tlv_stream = TlvStream::decode_with_known(
            cursor,
            &[TLV_UPFRONT_SHUTDOWN_SCRIPT, TLV_REQUIRE_CONFIRMED_INPUTS],
        )?;
        let tlvs = OpenChannel2Tlvs::from_stream(&tlv_stream);

        Ok(Self {
            chain_hash,
            temporary_channel_id,
            funding_feerate_perkw,
            commitment_feerate_perkw,
            funding_satoshis,
            dust_limit_satoshis,
            max_htlc_value_in_flight_msat,
            htlc_minimum_msat,
            to_self_delay,
            max_accepted_htlcs,
            locktime,
            funding_pubkey,
            revocation_basepoint,
            payment_basepoint,
            delayed_payment_basepoint,
            htlc_basepoint,
            first_per_commitment_point,
            second_per_commitment_point,
            channel_flags,
            tlvs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CHANNEL_ID_SIZE;

    fn dummy_pubkey() -> PublicKey {
        secp256k1::PublicKey::from_slice(&[0x02; 33]).unwrap()
    }

    #[test]
    fn encode_fixed_field_size() {
        let msg = OpenChannel2 {
            chain_hash: [0x42; CHAIN_HASH_SIZE],
            temporary_channel_id: ChannelId::new([0x42; CHANNEL_ID_SIZE]),
            funding_feerate_perkw: 2500,
            commitment_feerate_perkw: 1000,
            funding_satoshis: 100000,
            dust_limit_satoshis: 546,
            max_htlc_value_in_flight_msat: 150000000,
            htlc_minimum_msat: 1000,
            to_self_delay: 144,
            max_accepted_htlcs: 483,
            locktime: 800000,
            funding_pubkey: dummy_pubkey(),
            revocation_basepoint: dummy_pubkey(),
            payment_basepoint: dummy_pubkey(),
            delayed_payment_basepoint: dummy_pubkey(),
            htlc_basepoint: dummy_pubkey(),
            first_per_commitment_point: dummy_pubkey(),
            second_per_commitment_point: dummy_pubkey(),
            channel_flags: 0x00,
            tlvs: OpenChannel2Tlvs::default(),
        };
        let encoded = msg.encode();
        // 32 (chain) + 32 (channel_id) + 4 + 4 + 8 + 8 + 8 + 8 + 2 + 2 + 4 + 7*33 + 1 = 344 (no TLVs)
        assert_eq!(encoded.len(), 344);
    }

    #[test]
    fn roundtrip() {
        let original = OpenChannel2 {
            chain_hash: [0xAB; CHAIN_HASH_SIZE],
            temporary_channel_id: ChannelId::new([0xCD; CHANNEL_ID_SIZE]),
            funding_feerate_perkw: 3000,
            commitment_feerate_perkw: 1500,
            funding_satoshis: 200000,
            dust_limit_satoshis: 546,
            max_htlc_value_in_flight_msat: 200000000,
            htlc_minimum_msat: 2000,
            to_self_delay: 72,
            max_accepted_htlcs: 250,
            locktime: 900000,
            funding_pubkey: dummy_pubkey(),
            revocation_basepoint: dummy_pubkey(),
            payment_basepoint: dummy_pubkey(),
            delayed_payment_basepoint: dummy_pubkey(),
            htlc_basepoint: dummy_pubkey(),
            first_per_commitment_point: dummy_pubkey(),
            second_per_commitment_point: dummy_pubkey(),
            channel_flags: 0x01,
            tlvs: OpenChannel2Tlvs {
                upfront_shutdown_script: Some(vec![0x00, 0x14]),
                channel_type: Some(vec![0x01, 0x00]),
                require_confirmed_inputs: false,
            },
        };
        let encoded = original.encode();
        let decoded = OpenChannel2::decode(&encoded).unwrap();
        assert_eq!(original, decoded);
    }
}
