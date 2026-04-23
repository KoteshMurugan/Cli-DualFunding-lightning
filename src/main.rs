use clap::{Parser, Subcommand};
use hex::ToHex;
use std::str::FromStr;
use bitcoin::hashes::Hash;
use lightning_dual_funding::{DualFundingSession, Message, ChannelId, types::CHANNEL_ID_SIZE};

#[derive(Parser)]
#[command(name = "lightning-dual-funding")]
#[command(about = "BOLT 2 Interactive Transaction Construction (Dual Funding)")]
#[command(long_about = "Encode, decode, and simulate BOLT 2 dual funding protocol messages")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Simulate a complete dual funding negotiation (LOCAL, no network)
    #[command(about = "Run a full dual funding negotiation between initiator and responder")]
    Simulate {
        /// Initiator's funding amount in satoshis
        #[arg(long, default_value = "100000")]
        initiator_sats: u64,

        /// Responder's funding amount in satoshis
        #[arg(long, default_value = "50000")]
        responder_sats: u64,

        /// Enable Replace-by-Fee (RBF) negotiation
        #[arg(long)]
        rbf: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Fund a real channel on Bitcoin signet
    #[command(about = "Create and fund a dual-funded channel on signet")]
    Fund {
        /// Initiator's contribution in satoshis
        #[arg(long, default_value = "100000")]
        initiator_sats: u64,

        /// Responder's contribution in satoshis
        #[arg(long, default_value = "50000")]
        responder_sats: u64,

        /// Fee rate in sat/kw
        #[arg(long, default_value = "2500")]
        feerate_kw: u32,

        /// Initiator secret key (32 bytes hex). Defaults to deterministic test key.
        #[arg(long)]
        initiator_key: Option<String>,

        /// Responder secret key (32 bytes hex). Defaults to deterministic test key.
        #[arg(long)]
        responder_key: Option<String>,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,

        /// Sign but don't broadcast
        #[arg(long)]
        dry_run: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Bump the fee on an unconfirmed dual-funded transaction (RBF)
    #[command(about = "Replace an unconfirmed funding tx with a higher feerate version")]
    Rbf {
        /// New fee rate in sat/kw (must be higher than original)
        #[arg(long)]
        new_feerate_kw: u32,

        /// Initiator's contribution in satoshis (same as original fund command)
        #[arg(long, default_value = "100000")]
        initiator_sats: u64,

        /// Responder's contribution in satoshis (same as original fund command)
        #[arg(long, default_value = "50000")]
        responder_sats: u64,

        /// Initiator secret key (32 bytes hex)
        #[arg(long)]
        initiator_key: Option<String>,

        /// Responder secret key (32 bytes hex)
        #[arg(long)]
        responder_key: Option<String>,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,

        /// Sign but don't broadcast
        #[arg(long)]
        dry_run: bool,
    },

    /// Alice's wallet info (initiator side)
    #[command(about = "Show Alice's (initiator) wallet address and balance")]
    Alice {
        /// Initiator secret key (32 bytes hex). Defaults to deterministic test key.
        #[arg(long)]
        key: Option<String>,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,
    },

    /// Bob's wallet info (responder side)
    #[command(about = "Show Bob's (responder) wallet address and balance")]
    Bob {
        /// Responder secret key (32 bytes hex). Defaults to deterministic test key.
        #[arg(long)]
        key: Option<String>,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,
    },

    /// Check transaction status on signet
    #[command(about = "Get the status of a transaction")]
    Status {
        /// Transaction ID
        #[arg(long)]
        txid: String,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,

        /// Poll every 10s until confirmed
        #[arg(long)]
        watch: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Encode a BOLT message to hex
    #[command(about = "Encode a message type with optional parameters")]
    Encode {
        /// Message type (64=open_channel2, 65=accept_channel2, 66=tx_add_input, ...)
        #[arg(value_name = "TYPE")]
        msg_type: u16,

        /// Channel ID in hex
        #[arg(long)]
        channel_id: Option<String>,

        /// Serial ID (for add/remove messages)
        #[arg(long)]
        serial_id: Option<u64>,

        /// Amount in satoshis
        #[arg(long)]
        sats: Option<u64>,

        /// Prevtx in hex
        #[arg(long)]
        prevtx: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Decode a BOLT message from hex
    #[command(about = "Decode a hex-encoded message")]
    Decode {
        /// Hex-encoded message (with type prefix)
        #[arg(value_name = "HEX")]
        hex: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Demonstrate the protocol with examples
    #[command(about = "Show protocol flow with example messages")]
    Demo {
        /// Optional: show only a specific message type
        #[arg(long)]
        msg_type: Option<u16>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Inspect a message in detail
    #[command(about = "Analyze a message structure and field values")]
    Inspect {
        /// Hex-encoded message
        #[arg(value_name = "HEX")]
        hex: String,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Broadcast a raw transaction hex to signet
    #[command(about = "Broadcast a raw signed transaction to signet")]
    Broadcast {
        /// Raw transaction hex to broadcast
        #[arg(long)]
        tx_hex: String,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,
    },

    /// Alice initiates dual funding — saves partial tx to file for Bob to sign
    #[command(about = "Alice (initiator): fetch UTXOs, build partial tx, save to file for Bob")]
    AliceFund {
        /// Alice's contribution in satoshis
        #[arg(long, default_value = "50000")]
        sats: u64,

        /// Alice's secret key (32 bytes hex). Defaults to deterministic test key.
        #[arg(long)]
        key: Option<String>,

        /// Fee rate in sat/kw
        #[arg(long, default_value = "2500")]
        feerate_kw: u32,

        /// Output file for partial tx (Bob will read this)
        #[arg(long, default_value = "alice_partial.json")]
        out: String,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,
    },

    /// Bob completes dual funding — reads Alice's partial tx, adds his inputs, signs, broadcasts
    #[command(about = "Bob (responder): read Alice's partial tx, add inputs, sign and broadcast")]
    BobFund {
        /// Bob's contribution in satoshis
        #[arg(long, default_value = "25000")]
        sats: u64,

        /// Bob's secret key (32 bytes hex). Defaults to deterministic test key.
        #[arg(long)]
        key: Option<String>,

        /// Input file from Alice
        #[arg(long, default_value = "alice_partial.json")]
        input: String,

        /// Sign but don't broadcast
        #[arg(long)]
        dry_run: bool,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,

        /// Output result as JSON
        #[arg(long)]
        json: bool,
    },

    /// Cooperatively close a funded channel — both parties sign to split the 2-of-2 multisig
    #[command(about = "Cooperatively close a channel: both sign to unlock the 2-of-2 multisig output")]
    Close {
        /// Funding transaction ID. If omitted, read from channel_state.json.
        #[arg(long)]
        funding_txid: Option<String>,

        /// Vout index of the 2-of-2 output (usually 0). If omitted, read from channel_state.json.
        #[arg(long)]
        funding_vout: Option<u32>,

        /// Total sats in the 2-of-2 output. If omitted, read from channel_state.json.
        #[arg(long)]
        funding_sats: Option<u64>,

        /// How many sats Alice gets back. If omitted, deducted equally minus close fee.
        #[arg(long)]
        alice_sats: Option<u64>,

        /// How many sats Bob gets back. If omitted, deducted equally minus close fee.
        #[arg(long)]
        bob_sats: Option<u64>,

        /// Fee rate in sat/kw for the closing tx
        #[arg(long, default_value = "2500")]
        feerate_kw: u32,

        /// Initiator secret key (Alice). Defaults to deterministic test key.
        #[arg(long)]
        initiator_key: Option<String>,

        /// Responder secret key (Bob). Defaults to deterministic test key.
        #[arg(long)]
        responder_key: Option<String>,

        /// Esplora API URL
        #[arg(long, default_value = "https://mutinynet.com/api")]
        esplora_url: String,

        /// Sign but don't broadcast
        #[arg(long)]
        dry_run: bool,

        /// Output result as JSON
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Simulate {
            initiator_sats,
            responder_sats,
            rbf,
            json,
        } => cmd_simulate(initiator_sats, responder_sats, rbf, json),

        Commands::Fund {
            initiator_sats,
            responder_sats,
            feerate_kw,
            initiator_key,
            responder_key,
            esplora_url,
            dry_run,
            json,
        } => cmd_fund(initiator_sats, responder_sats, feerate_kw, initiator_key, responder_key, &esplora_url, dry_run, json),

        Commands::Rbf {
            new_feerate_kw,
            initiator_key,
            responder_key,
            initiator_sats,
            responder_sats,
            esplora_url,
            dry_run,
        } => cmd_rbf(new_feerate_kw, initiator_key, responder_key, initiator_sats, responder_sats, &esplora_url, dry_run),

        Commands::Alice { key, esplora_url } => cmd_wallet_info("Alice", "initiator", key, &esplora_url),

        Commands::Bob { key, esplora_url } => cmd_wallet_info("Bob", "responder", key, &esplora_url),

        Commands::Status { txid, esplora_url, watch, json } => {
            cmd_status(&txid, &esplora_url, watch, json)
        }

        Commands::Encode {
            msg_type,
            channel_id,
            serial_id,
            sats,
            prevtx,
            json,
        } => cmd_encode(msg_type, channel_id, serial_id, sats, prevtx, json),

        Commands::Decode { hex, json } => cmd_decode(&hex, json),

        Commands::Demo { msg_type, json } => cmd_demo(msg_type, json),

        Commands::Inspect { hex, json } => cmd_inspect(&hex, json),

        Commands::Broadcast { tx_hex, esplora_url } => cmd_broadcast(&tx_hex, &esplora_url),

        Commands::AliceFund { sats, key, feerate_kw, out, esplora_url } => {
            cmd_alice_fund(sats, key, feerate_kw, &out, &esplora_url)
        }

        Commands::BobFund { sats, key, input, dry_run, esplora_url, json } => {
            cmd_bob_fund(sats, key, &input, dry_run, &esplora_url, json)
        }

        Commands::Close {
            funding_txid, funding_vout, funding_sats,
            alice_sats, bob_sats, feerate_kw,
            initiator_key, responder_key, esplora_url, dry_run, json,
        } => cmd_close(
            funding_txid, funding_vout, funding_sats,
            alice_sats, bob_sats, feerate_kw,
            initiator_key, responder_key, &esplora_url, dry_run, json,
        ),
    }
}

fn cmd_simulate(initiator_sats: u64, responder_sats: u64, rbf: bool, json: bool) {
    let mut session = DualFundingSession::new(initiator_sats, responder_sats);

    match session.simulate() {
        Ok(()) => {
            if json {
                println!(
                    "{{\"status\":\"success\",\"initiator_sats\":{},\"responder_sats\":{},\"rbf\":{},\"transcript_entries\":{}}}",
                    initiator_sats,
                    responder_sats,
                    rbf,
                    session.transcript.len()
                );
            } else {
                println!("✓ Dual funding negotiation completed successfully");
                println!("  Initiator contribution: {} sats", initiator_sats);
                println!("  Responder contribution: {} sats", responder_sats);
                println!("  Channel ID: {}", session.channel_id);
                println!("  Transcript entries: {}", session.transcript.len());
                if rbf {
                    println!("  RBF: enabled");
                }
                println!("\nFinal state:");
                println!("  {}", session.state_summary());
            }
        }
        Err(e) => {
            if json {
                println!("{{\"status\":\"error\",\"message\":\"{}\"}}", e);
            } else {
                eprintln!("✗ Simulation failed: {}", e);
            }
            std::process::exit(1);
        }
    }
}

fn cmd_encode(
    msg_type: u16,
    channel_id: Option<String>,
    serial_id: Option<u64>,
    _sats: Option<u64>,
    _prevtx: Option<String>,
    json: bool,
) {
    // Create a dummy channel_id if not provided
    let ch_id = if let Some(hex_str) = channel_id {
        match hex::decode(&hex_str) {
            Ok(bytes) if bytes.len() == CHANNEL_ID_SIZE => {
                let mut arr = [0u8; CHANNEL_ID_SIZE];
                arr.copy_from_slice(&bytes);
                ChannelId::new(arr)
            }
            _ => {
                eprintln!("Error: invalid channel ID (expected 64 hex chars)");
                std::process::exit(1);
            }
        }
    } else {
        ChannelId::new([0xAA; CHANNEL_ID_SIZE])
    };

    // Create a minimal message based on type
    let msg = match msg_type {
        70 => {
            // tx_complete
            Message::TxComplete(lightning_dual_funding::msgs::TxComplete { channel_id: ch_id })
        }
        74 => {
            // tx_abort
            Message::TxAbort(lightning_dual_funding::msgs::TxAbort::new(ch_id, "test abort"))
        }
        68 => {
            // tx_remove_input
            Message::TxRemoveInput(lightning_dual_funding::msgs::TxRemoveInput {
                channel_id: ch_id,
                serial_id: serial_id.unwrap_or(0),
            })
        }
        69 => {
            // tx_remove_output
            Message::TxRemoveOutput(lightning_dual_funding::msgs::TxRemoveOutput {
                channel_id: ch_id,
                serial_id: serial_id.unwrap_or(0),
            })
        }
        _ => {
            if json {
                println!("{{\"status\":\"error\",\"message\":\"message type {} not yet supported in encode\"}}", msg_type);
            } else {
                eprintln!("Error: message type {} encode not yet implemented", msg_type);
            }
            std::process::exit(1);
        }
    };

    let encoded = msg.encode();
    let hex_out = encoded.encode_hex::<String>();

    if json {
        println!(
            "{{\"msg_type\":{},\"hex\":\"{}\",\"size\":{}}}",
            msg.msg_type(),
            hex_out,
            encoded.len()
        );
    } else {
        println!("Message type: {}", msg.msg_type());
        println!("Hex: {}", hex_out);
        println!("Size: {} bytes", encoded.len());
    }
}

fn cmd_decode(hex_str: &str, json: bool) {
    match hex::decode(hex_str) {
        Err(e) => {
            if json {
                println!("{{\"status\":\"error\",\"message\":\"invalid hex: {}\"}}", e);
            } else {
                eprintln!("Error: invalid hex encoding: {}", e);
            }
            std::process::exit(1);
        }
        Ok(bytes) => {
            match Message::decode(&bytes) {
                Ok(msg) => {
                    if json {
                        println!(
                            "{{\"msg_type\":{},\"message_type\":\"{}\",\"size\":{}}}",
                            msg.msg_type(),
                            format_msg_type(msg.msg_type()),
                            bytes.len()
                        );
                    } else {
                        println!("✓ Decoded successfully");
                        println!("Message type: {} ({})", msg.msg_type(), format_msg_type(msg.msg_type()));
                        println!("Size: {} bytes", bytes.len());
                        println!("Details: {:?}", msg);
                    }
                }
                Err(e) => {
                    if json {
                        println!("{{\"status\":\"error\",\"message\":\"decode failed: {}\"}}", e);
                    } else {
                        eprintln!("✗ Decode failed: {}", e);
                    }
                    std::process::exit(1);
                }
            }
        }
    }
}

fn cmd_demo(msg_type_filter: Option<u16>, json: bool) {
    let examples = vec![
        (64, "open_channel2", "Initiator proposes a dual-funded channel with their contribution"),
        (65, "accept_channel2", "Responder accepts the channel proposal with their parameters"),
        (66, "tx_add_input", "Party adds an input to the shared transaction"),
        (67, "tx_add_output", "Party adds an output to the shared transaction"),
        (68, "tx_remove_input", "Party removes a previously added input"),
        (69, "tx_remove_output", "Party removes a previously added output"),
        (70, "tx_complete", "Party signals they've finished adding inputs/outputs"),
        (71, "tx_signatures", "Party provides witness signatures for their inputs"),
        (72, "tx_init_rbf", "Initiator proposes Replace-By-Fee (fee bump)"),
        (73, "tx_ack_rbf", "Responder accepts the RBF proposal"),
        (74, "tx_abort", "Party aborts the channel negotiation"),
    ];

    if json {
        println!("{{\"message_types\":[");
        for (i, (code, name, desc)) in examples.iter().enumerate() {
            if let Some(filter) = msg_type_filter {
                if *code != filter {
                    continue;
                }
            }
            if i > 0 {
                println!(",");
            }
            println!(
                "{{\"type\":{},\"name\":\"{}\",\"description\":\"{}\"}}",
                code, name, desc
            );
        }
        println!("]}}");
    } else {
        println!("\n╔══════════════════════════════════════════════════════════════╗");
        println!("║  BOLT 2 Dual Funding Protocol Message Types                 ║");
        println!("╚══════════════════════════════════════════════════════════════╝\n");

        for (code, name, desc) in examples {
            if let Some(filter) = msg_type_filter {
                if code != filter {
                    continue;
                }
            }
            println!("  Type {}: {}", code, name);
            println!("    {}\n", desc);
        }

        println!("Protocol flow:");
        println!("  1. Initiator → Responder: open_channel2");
        println!("  2. Responder → Initiator: accept_channel2");
        println!("  3. Both exchange: tx_add_input, tx_add_output, tx_remove_*");
        println!("  4. Both send: tx_complete");
        println!("  5. Responder → Initiator: tx_signatures (responder signs first)");
        println!("  6. Initiator → Responder: tx_signatures");
        println!("  ✓ Channel funded!");
    }
}

fn cmd_inspect(hex_str: &str, json: bool) {
    match hex::decode(hex_str) {
        Err(e) => {
            eprintln!("Error: invalid hex: {}", e);
            std::process::exit(1);
        }
        Ok(bytes) => {
            match Message::decode(&bytes) {
                Ok(msg) => {
                    if json {
                        println!("{{\"type\":{},\"name\":\"{}\",\"size\":{},\"analysis\":\"message decoded successfully\"}}",
                            msg.msg_type(),
                            format_msg_type(msg.msg_type()),
                            bytes.len()
                        );
                    } else {
                        println!("╔════════════════════════════════════════╗");
                        println!("║         Message Inspection             ║");
                        println!("╚════════════════════════════════════════╝\n");
                        println!("Message Type: {} ({})", msg.msg_type(), format_msg_type(msg.msg_type()));
                        println!("Total Size:   {} bytes", bytes.len());
                        println!("Hex Dump:     {}", hex_str);
                        println!("\nAnalysis:");
                        match msg {
                            Message::OpenChannel2(ref m) => {
                                println!("  ✓ Valid open_channel2 message");
                                println!("  - Channel ID: {}", m.temporary_channel_id);
                                println!("  - Funding amount: {} sats", m.funding_satoshis);
                                println!("  - Locktime: {}", m.locktime);
                            }
                            Message::AcceptChannel2(ref m) => {
                                println!("  ✓ Valid accept_channel2 message");
                                println!("  - Channel ID: {}", m.temporary_channel_id);
                                println!("  - Funding amount: {} sats", m.funding_satoshis);
                            }
                            Message::TxComplete(ref m) => {
                                println!("  ✓ Valid tx_complete message");
                                println!("  - Channel ID: {}", m.channel_id);
                            }
                            Message::TxAbort(ref m) => {
                                println!("  ✓ Valid tx_abort message");
                                println!("  - Channel ID: {}", m.channel_id);
                                println!("  - Reason length: {} bytes", m.data.len());
                            }
                            Message::TxAddInput(ref m) => {
                                println!("  ✓ Valid tx_add_input message");
                                println!("  - Channel ID: {}", m.channel_id);
                                println!("  - Serial ID: {} ({})", m.serial_id, if m.serial_id % 2 == 0 { "initiator" } else { "responder" });
                            }
                            Message::TxAddOutput(ref m) => {
                                println!("  ✓ Valid tx_add_output message");
                                println!("  - Channel ID: {}", m.channel_id);
                                println!("  - Serial ID: {} ({})", m.serial_id, if m.serial_id % 2 == 0 { "initiator" } else { "responder" });
                                println!("  - Amount: {} sats", m.sats);
                            }
                            Message::TxRemoveInput(ref m) => {
                                println!("  ✓ Valid tx_remove_input message");
                                println!("  - Channel ID: {}", m.channel_id);
                                println!("  - Serial ID: {}", m.serial_id);
                            }
                            Message::TxRemoveOutput(ref m) => {
                                println!("  ✓ Valid tx_remove_output message");
                                println!("  - Channel ID: {}", m.channel_id);
                                println!("  - Serial ID: {}", m.serial_id);
                            }
                            Message::TxSignatures(ref m) => {
                                println!("  ✓ Valid tx_signatures message");
                                println!("  - Channel ID: {}", m.channel_id);
                                println!("  - Txid: {}", m.txid);
                            }
                            Message::TxInitRbf(ref m) => {
                                println!("  ✓ Valid tx_init_rbf message");
                                println!("  - Channel ID: {}", m.channel_id);
                                println!("  - Locktime: {}", m.locktime);
                            }
                            Message::TxAckRbf(ref m) => {
                                println!("  ✓ Valid tx_ack_rbf message");
                                println!("  - Channel ID: {}", m.channel_id);
                            }
                            Message::Unknown { msg_type, .. } => {
                                if msg_type % 2 == 0 {
                                    println!("  ⚠ Unknown message type: {} (even type, implementation required)", msg_type);
                                } else {
                                    println!("  ⚠ Unknown message type: {} (odd type, safe to ignore)", msg_type);
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("✗ Decode failed: {}", e);
                    eprintln!("\nHex dump: {}", hex_str);
                    eprintln!("Bytes: {:?}", bytes);
                    std::process::exit(1);
                }
            }
        }
    }
}

fn format_msg_type(code: u16) -> &'static str {
    match code {
        64 => "open_channel2",
        65 => "accept_channel2",
        66 => "tx_add_input",
        67 => "tx_add_output",
        68 => "tx_remove_input",
        69 => "tx_remove_output",
        70 => "tx_complete",
        71 => "tx_signatures",
        72 => "tx_init_rbf",
        73 => "tx_ack_rbf",
        74 => "tx_abort",
        _ if code % 2 == 0 => "unknown_even",
        _ => "unknown_odd",
    }
}

/// Parse a hex secret key string into a 32-byte array, or use a default seed.
fn parse_key(hex_key: Option<String>, default_seed: [u8; 32]) -> [u8; 32] {
    match hex_key {
        None => default_seed,
        Some(s) => {
            let bytes = hex::decode(&s).unwrap_or_else(|_| {
                eprintln!("Error: invalid key hex (must be 64 hex chars)");
                std::process::exit(1);
            });
            if bytes.len() != 32 {
                eprintln!("Error: key must be exactly 32 bytes (64 hex chars), got {}", bytes.len());
                std::process::exit(1);
            }
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&bytes);
            arr
        }
    }
}

fn cmd_fund(
    initiator_sats: u64,
    responder_sats: u64,
    feerate_kw: u32,
    initiator_key: Option<String>,
    responder_key: Option<String>,
    esplora_url: &str,
    dry_run: bool,
    json: bool,
) {
    use lightning_dual_funding::{EsploraClient, PartyWallet};

    let init_seed = parse_key(initiator_key, [0x01; 32]);
    let resp_seed = parse_key(responder_key, [0x02; 32]);

    let alice = PartyWallet::from_seed(&init_seed, b"initiator").unwrap_or_else(|e| {
        eprintln!("Error: {}", e); std::process::exit(1);
    });
    let bob = PartyWallet::from_seed(&resp_seed, b"responder").unwrap_or_else(|e| {
        eprintln!("Error: {}", e); std::process::exit(1);
    });
    let alice_pubkey = hex::encode(alice.public_key.serialize());
    let bob_pubkey   = hex::encode(bob.public_key.serialize());

    if !json {
        println!("Alice (initiator) address: {}", alice.address);
        println!("Bob   (responder) address: {}", bob.address);
        println!("Fund these addresses from https://faucet.mutinynet.com if needed.\n");
    }

    let esplora = EsploraClient::new(esplora_url);
    let mut session = DualFundingSession::new(initiator_sats, responder_sats);

    match session.run_signet_with_keys(initiator_sats, responder_sats, feerate_kw, init_seed, resp_seed, &esplora, dry_run) {
        Ok(tx) => {
            // Save channel state so `close` can auto-read it later
            if !dry_run {
                let state = ChannelState {
                    funding_txid: tx.txid.clone(),
                    funding_vout: 0,
                    funding_amount_sats: initiator_sats + responder_sats,
                    alice_sats: initiator_sats,
                    bob_sats: responder_sats,
                    alice_pubkey: alice_pubkey.clone(),
                    bob_pubkey: bob_pubkey.clone(),
                    feerate_kw,
                };
                if let Ok(s) = serde_json::to_string_pretty(&state) {
                    let _ = std::fs::write("channel_state.json", &s);
                }
            }

            if json {
                println!("{}", serde_json::json!({
                    "status": if dry_run { "dry_run" } else { "broadcast" },
                    "txid": tx.txid,
                    "raw_hex": tx.raw_hex,
                    "funding_sats": initiator_sats + responder_sats,
                    "alice_sats": initiator_sats,
                    "bob_sats": responder_sats,
                    "url": format!("https://mutinynet.com/tx/{}", tx.txid),
                }));
            } else {
                println!("✓ Funding transaction created");
                println!("  Alice: {} sats | Bob: {} sats | Total: {} sats",
                    initiator_sats, responder_sats, initiator_sats + responder_sats);
                println!("  Feerate: {} sat/kw | Txid: {}", feerate_kw, tx.txid);
                if dry_run {
                    println!("\nDry run — not broadcast. Raw hex:");
                    println!("{}", tx.raw_hex);
                    println!("\nTo broadcast: cargo run -- broadcast --tx-hex {}", tx.raw_hex);
                } else {
                    println!("  Channel state saved to: channel_state.json");
                    println!("\nTo close: cargo run -- close  (reads channel_state.json automatically)");
                }
            }
        }
        Err(e) => {
            if json {
                eprintln!("{}", serde_json::json!({"status":"error","error": e}));
            } else {
                eprintln!("✗ Funding failed: {}", e);
            }
            std::process::exit(1);
        }
    }
}

fn cmd_rbf(
    new_feerate_kw: u32,
    initiator_key: Option<String>,
    responder_key: Option<String>,
    initiator_sats: u64,
    responder_sats: u64,
    esplora_url: &str,
    dry_run: bool,
) {
    use lightning_dual_funding::EsploraClient;

    let init_seed = parse_key(initiator_key, [0x01; 32]);
    let resp_seed = parse_key(responder_key, [0x02; 32]);

    // First run a real full negotiation (dry_run=true — don't broadcast the initial tx).
    // This brings the session state machine to Complete, which is required before tx_init_rbf.
    let esplora = EsploraClient::new(esplora_url);
    let mut session = DualFundingSession::new(initiator_sats, responder_sats);

    session.run_signet_with_keys(
        initiator_sats, responder_sats,
        new_feerate_kw,   // use the new feerate so UTXOs cover the cost
        init_seed, resp_seed,
        &esplora,
        true, // dry_run — don't broadcast the initial negotiation
    ).unwrap_or_else(|e| {
        eprintln!("✗ Initial negotiation failed: {}", e); std::process::exit(1);
    });

    // Now do the real BOLT 2 RBF round: tx_init_rbf → tx_ack_rbf → re-negotiate → sign → broadcast
    session.run_rbf_signet_with_keys(
        initiator_sats, responder_sats,
        new_feerate_kw,
        init_seed, resp_seed,
        &esplora,
        dry_run,
    ).unwrap_or_else(|e| {
        eprintln!("✗ RBF failed: {}", e);
        eprintln!("  Note: RBF only works if the original tx is still unconfirmed in the mempool.");
        std::process::exit(1);
    });
}

fn cmd_wallet_info(name: &str, role: &str, key: Option<String>, esplora_url: &str) {
    use lightning_dual_funding::{EsploraClient, PartyWallet};

    let default_seed = if role == "initiator" { [0x01u8; 32] } else { [0x02u8; 32] };
    let seed = parse_key(key, default_seed);
    let label = if role == "initiator" { b"initiator" as &[u8] } else { b"responder" as &[u8] };

    let wallet = PartyWallet::from_seed(&seed, label).unwrap_or_else(|e| {
        eprintln!("Error creating wallet: {}", e); std::process::exit(1);
    });

    println!("\n╔════════════════════════════════════════╗");
    println!("║   {} ({})                  ║", name, role);
    println!("╚════════════════════════════════════════╝\n");
    println!("Address: {}", wallet.address);
    println!("Pubkey:  {}", hex::encode(wallet.public_key.serialize()));
    println!();

    let esplora = EsploraClient::new(esplora_url);
    match esplora.get_utxos(&wallet.address) {
        Ok(utxos) => {
            let confirmed: Vec<_> = utxos.iter().filter(|u| u.status.confirmed).collect();
            let unconfirmed: Vec<_> = utxos.iter().filter(|u| !u.status.confirmed).collect();
            let total_confirmed: u64 = confirmed.iter().map(|u| u.value).sum();
            let total_unconfirmed: u64 = unconfirmed.iter().map(|u| u.value).sum();

            println!("Balance: {} sats confirmed, {} sats unconfirmed", total_confirmed, total_unconfirmed);
            if confirmed.is_empty() && unconfirmed.is_empty() {
                println!("\nNo UTXOs found. Send signet coins from:");
                println!("  https://faucet.mutinynet.com");
                println!("  → {}", wallet.address);
            } else {
                println!("\nUTXOs:");
                for u in &confirmed {
                    println!("  ✓ {}:{} — {} sats (confirmed)", u.txid, u.vout, u.value);
                }
                for u in &unconfirmed {
                    println!("  ⏳ {}:{} — {} sats (unconfirmed)", u.txid, u.vout, u.value);
                }
            }
        }
        Err(e) => {
            println!("Could not fetch UTXOs: {}", e);
            println!("Send signet coins to: {}", wallet.address);
        }
    }
    println!();
}

fn cmd_status(txid: &str, esplora_url: &str, watch: bool, json: bool) {
    use lightning_dual_funding::EsploraClient;
    use std::thread;
    use std::time::Duration;

    let esplora = EsploraClient::new(esplora_url);

    if watch {
        println!("Watching {} (polling every 10s, Ctrl+C to stop)...", txid);
    }

    loop {
        match esplora.get_tx_status(txid) {
            Ok(status) => {
                if json {
                    println!(
                        "{{\"txid\":\"{}\",\"confirmed\":{},\"block_height\":{}}}",
                        txid, status.confirmed, status.block_height.unwrap_or(0)
                    );
                } else if status.confirmed {
                    println!("✓ Confirmed in block {}", status.block_height.unwrap_or(0));
                    if let Some(hash) = &status.block_hash {
                        println!("  Block: {}", hash);
                    }
                    println!("  View: https://mutinynet.com/tx/{}", txid);
                } else {
                    println!("⏳ Pending (mempool)... https://mutinynet.com/tx/{}", txid);
                }

                if status.confirmed || !watch {
                    break;
                }
                // Not confirmed and --watch: sleep then poll again
                thread::sleep(Duration::from_secs(10));
            }
            Err(e) => {
                if json {
                    println!("{{\"status\":\"error\",\"message\":\"{}\"}}", e);
                } else {
                    eprintln!("✗ Status check failed: {}", e);
                    if watch {
                        eprintln!("  Retrying in 10s...");
                        thread::sleep(Duration::from_secs(10));
                        continue;
                    }
                }
                if !watch { std::process::exit(1); }
            }
        }
    }
}

fn cmd_broadcast(tx_hex: &str, esplora_url: &str) {
    use lightning_dual_funding::EsploraClient;

    let esplora = EsploraClient::new(esplora_url);
    println!("Broadcasting transaction...");
    match esplora.broadcast_tx(tx_hex) {
        Ok(txid) => {
            println!("✓ Broadcast successful!");
            println!("  Txid: {}", txid);
            println!("  View: https://mutinynet.com/tx/{}", txid);
        }
        Err(e) => {
            eprintln!("✗ Broadcast failed: {}", e);
            std::process::exit(1);
        }
    }
}

/// Partial tx file written by Alice, read by Bob.
/// Alice pre-signs her inputs so Bob never needs Alice's secret key.
#[derive(serde::Serialize, serde::Deserialize)]
struct PartialTx {
    alice_address: String,
    alice_pubkey: String,
    alice_sats: u64,
    feerate_kw: u32,
    /// Alice's UTXOs: (txid, vout, value_sats)
    alice_utxos: Vec<(String, u32, u64)>,
    /// Alice's pre-signed witnesses per input: [[sig_hex, pubkey_hex], ...]
    /// Bob plugs these directly into the final tx without needing Alice's key.
    alice_witnesses: Vec<Vec<String>>,
}

/// Channel state file written after funding, used for cooperative close
#[derive(serde::Serialize, serde::Deserialize)]
struct ChannelState {
    funding_txid: String,
    funding_vout: u32,
    funding_amount_sats: u64,
    alice_sats: u64,
    bob_sats: u64,
    alice_pubkey: String,
    bob_pubkey: String,
    feerate_kw: u32,
}

fn cmd_alice_fund(sats: u64, key: Option<String>, feerate_kw: u32, out_file: &str, esplora_url: &str) {
    use lightning_dual_funding::{EsploraClient, PartyWallet, funding, sign_input_to_witness};

    let seed = parse_key(key, [0x01; 32]);
    let mut alice = PartyWallet::from_seed(&seed, b"initiator").unwrap_or_else(|e| {
        eprintln!("Error: {}", e); std::process::exit(1);
    });

    println!("\n╔════════════════════════════════════════╗");
    println!("║   ALICE — DUAL FUNDING INITIATOR       ║");
    println!("╚════════════════════════════════════════╝\n");
    println!("Alice address: {}", alice.address);
    println!("Alice pubkey:  {}", hex::encode(alice.public_key.serialize()));
    println!("Contribution:  {} sats\n", sats);

    let esplora = EsploraClient::new(esplora_url);
    let est_weight = funding::estimate_tx_weight(2, 3);
    let est_fee    = funding::estimate_fee_sats(est_weight, feerate_kw);

    println!("Fetching Alice's UTXOs from signet...");
    alice.select_utxos(&esplora, sats, est_fee / 2).unwrap_or_else(|e| {
        eprintln!("✗ No UTXOs: {}", e);
        eprintln!("  Send signet coins to: {}", alice.address);
        eprintln!("  Faucet: https://faucet.mutinynet.com");
        std::process::exit(1);
    });
    println!("✓ Alice has {} sats across {} UTXO(s):", alice.total_value(), alice.utxos.len());
    for u in &alice.utxos { println!("   {}:{} — {} sats", u.txid, u.vout, u.value_sats); }

    // Pre-sign Alice's inputs so Bob never needs Alice's secret key.
    // We build a skeleton tx (just Alice's inputs, no outputs yet) for signing.
    // Bob will add his inputs and outputs, but Alice's witness stack is independent
    // of other inputs — BIP143 commits to the input's own scriptPubKey and value only.
    let alice_hash = bitcoin::hashes::hash160::Hash::hash(&alice.public_key.serialize());
    let alice_script = bitcoin::blockdata::script::Builder::new()
        .push_int(0).push_slice(alice_hash.to_byte_array()).into_script();

    // We use SIGHASH_ANYONECANPAY|SIGHASH_NONE (0x82) so Alice's signature stays valid
    // after Bob adds his inputs and outputs. SIGHASH_ALL would commit to hashPrevouts
    // (all inputs) and hashOutputs — both change when Bob adds his contribution.
    let mut skeleton = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::locktime::absolute::LockTime::ZERO,
        input: alice.utxos.iter().map(|u| bitcoin::TxIn {
            previous_output: bitcoin::OutPoint {
                txid: bitcoin::Txid::from_str(&u.txid).unwrap(),
                vout: u.vout,
            },
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: bitcoin::Witness::new(),
        }).collect(),
        output: vec![],
    };

    println!("\nPre-signing Alice's inputs...");
    let mut alice_witnesses: Vec<Vec<String>> = Vec::new();
    for (idx, utxo) in alice.utxos.iter().enumerate() {
        match sign_input_to_witness(&skeleton, idx, &alice.secret_key, &alice_script, utxo.value_sats) {
            Ok(witness) => {
                println!("   ✓ Input {}:{} signed", utxo.txid, utxo.vout);
                alice_witnesses.push(witness);
            }
            Err(e) => { eprintln!("✗ Signing failed: {}", e); std::process::exit(1); }
        }
    }

    let partial = PartialTx {
        alice_address: alice.address.clone(),
        alice_pubkey: hex::encode(alice.public_key.serialize()),
        alice_sats: sats,
        feerate_kw,
        alice_utxos: alice.utxos.iter().map(|u| (u.txid.clone(), u.vout, u.value_sats)).collect(),
        alice_witnesses,
    };

    let json_str = serde_json::to_string_pretty(&partial).unwrap_or_else(|e| {
        eprintln!("Error serializing: {}", e); std::process::exit(1);
    });
    std::fs::write(out_file, &json_str).unwrap_or_else(|e| {
        eprintln!("Error writing {}: {}", out_file, e); std::process::exit(1);
    });

    println!("\n✓ Partial tx saved to: {}", out_file);
    println!("  Alice's inputs are pre-signed — Bob does NOT need Alice's key.");
    println!("\nNow run on Bob's terminal:");
    println!("  cargo run -- bob-fund --sats <BOB_SATS> --input {}", out_file);
}

fn cmd_bob_fund(sats: u64, key: Option<String>, input_file: &str, dry_run: bool, esplora_url: &str, json: bool) {
    use lightning_dual_funding::{EsploraClient, PartyWallet, funding};

    let seed = parse_key(key, [0x02; 32]);
    let mut bob = PartyWallet::from_seed(&seed, b"responder").unwrap_or_else(|e| {
        eprintln!("Error: {}", e); std::process::exit(1);
    });

    println!("\n╔════════════════════════════════════════╗");
    println!("║   BOB — DUAL FUNDING RESPONDER         ║");
    println!("╚════════════════════════════════════════╝\n");

    let json_str = std::fs::read_to_string(input_file).unwrap_or_else(|e| {
        eprintln!("Error reading {}: {}", input_file, e);
        eprintln!("Run 'cargo run -- alice-fund' first on Alice's terminal.");
        std::process::exit(1);
    });
    let partial: PartialTx = serde_json::from_str(&json_str).unwrap_or_else(|e| {
        eprintln!("Error parsing {}: {}", input_file, e); std::process::exit(1);
    });

    println!("Read Alice's partial tx from: {}", input_file);
    println!("Alice address:  {}", partial.alice_address);
    println!("Alice pubkey:   {}", partial.alice_pubkey);
    println!("Alice sats:     {} | UTXOs: {}", partial.alice_sats, partial.alice_utxos.len());
    for (txid, vout, val) in &partial.alice_utxos {
        println!("  {}:{} — {} sats (pre-signed ✓)", txid, vout, val);
    }
    println!("\nBob address:   {}", bob.address);
    println!("Bob sats:      {}\n", sats);

    let esplora = EsploraClient::new(esplora_url);
    let feerate_kw = partial.feerate_kw;
    let num_inputs = partial.alice_utxos.len() + 1;
    let est_weight = funding::estimate_tx_weight(num_inputs, 3);
    let est_fee    = funding::estimate_fee_sats(est_weight, feerate_kw);

    println!("Fetching Bob's UTXOs from signet...");
    bob.select_utxos(&esplora, sats, est_fee / 2).unwrap_or_else(|e| {
        eprintln!("✗ No UTXOs: {}", e);
        eprintln!("  Send signet coins to: {}", bob.address);
        eprintln!("  Faucet: https://faucet.mutinynet.com");
        std::process::exit(1);
    });
    println!("✓ Bob has {} sats across {} UTXO(s):", bob.total_value(), bob.utxos.len());
    for u in &bob.utxos { println!("   {}:{} — {} sats", u.txid, u.vout, u.value_sats); }

    // Reconstruct pubkeys and scripts
    let alice_pk_bytes = hex::decode(&partial.alice_pubkey).unwrap_or_else(|_| {
        eprintln!("Bad alice pubkey"); std::process::exit(1);
    });
    let alice_pk = secp256k1::PublicKey::from_slice(&alice_pk_bytes).unwrap_or_else(|e| {
        eprintln!("Bad alice pubkey: {}", e); std::process::exit(1);
    });
    let alice_hash = bitcoin::hashes::hash160::Hash::hash(&alice_pk.serialize());
    let alice_script = bitcoin::blockdata::script::Builder::new()
        .push_int(0).push_slice(alice_hash.to_byte_array()).into_script();

    let bob_hash = bitcoin::hashes::hash160::Hash::hash(&bob.public_key.serialize());
    let bob_script = bitcoin::blockdata::script::Builder::new()
        .push_int(0).push_slice(bob_hash.to_byte_array()).into_script();

    let alice_total: u64 = partial.alice_utxos.iter().map(|(_, _, v)| v).sum();
    let bob_total: u64   = bob.utxos.iter().map(|u| u.value_sats).sum();
    let actual_fee  = funding::estimate_fee_sats(est_weight, feerate_kw);
    let change_alice = alice_total.saturating_sub(partial.alice_sats + actual_fee / 2);
    let change_bob   = bob_total.saturating_sub(sats + actual_fee / 2);
    let funding_amount = partial.alice_sats + sats;

    println!("\nBuilding funding transaction...");
    println!("  Funding:      {} sats (2-of-2 P2WSH multisig)", funding_amount);
    println!("  Fee:          {} sats ({} sat/kw)", actual_fee, feerate_kw);
    println!("  Alice change: {} sats", change_alice);
    println!("  Bob change:   {} sats", change_bob);

    // Build the complete tx: Alice's inputs (pre-signed) + Bob's inputs (Bob signs now)
    // We use a dummy secret key for Alice's inputs — Bob will inject Alice's pre-signed witnesses
    let dummy_alice_key = secp256k1::SecretKey::from_byte_array([0x01; 32]).unwrap();
    let alice_inputs: Vec<funding::SignableInput> = partial.alice_utxos.iter()
        .map(|(txid, vout, val)| funding::SignableInput {
            txid: bitcoin::Txid::from_str(txid).unwrap(),
            vout: *vout, amount_sats: *val, script_pubkey: alice_script.clone(),
        }).collect();
    let bob_inputs: Vec<funding::SignableInput> = bob.utxos.iter()
        .map(|u| funding::SignableInput {
            txid: bitcoin::Txid::from_str(&u.txid).unwrap(),
            vout: u.vout, amount_sats: u.value_sats, script_pubkey: bob_script.clone(),
        }).collect();

    match funding::build_and_sign_funding_transaction(
        alice_inputs, bob_inputs,
        &dummy_alice_key, &bob.secret_key,
        funding_amount, change_alice, change_bob, feerate_kw,
    ) {
        Ok(tx) => {
            // Replace dummy Alice witnesses with her real pre-signed ones
            let mut final_tx: bitcoin::Transaction = bitcoin::consensus::deserialize(
                &hex::decode(&tx.raw_hex).unwrap()
            ).unwrap();

            for (idx, witness_items) in partial.alice_witnesses.iter().enumerate() {
                let mut w = bitcoin::Witness::new();
                for item in witness_items {
                    w.push(hex::decode(item).unwrap_or_default());
                }
                final_tx.input[idx].witness = w;
            }

            let final_hex = bitcoin::consensus::encode::serialize_hex(&final_tx);
            let serialized = bitcoin::consensus::serialize(&final_tx);
            let txid_hash = bitcoin::hashes::sha256d::Hash::hash(&serialized);
            let final_txid = bitcoin::Txid::from_byte_array(txid_hash.to_byte_array());

            // Save channel state for cooperative close later
            let channel_state = ChannelState {
                funding_txid: final_txid.to_string(),
                funding_vout: 0,
                funding_amount_sats: funding_amount,
                alice_sats: partial.alice_sats,
                bob_sats: sats,
                alice_pubkey: partial.alice_pubkey.clone(),
                bob_pubkey: hex::encode(bob.public_key.serialize()),
                feerate_kw,
            };
            let state_json = serde_json::to_string_pretty(&channel_state).unwrap();
            let _ = std::fs::write("channel_state.json", &state_json);

            if dry_run {
                if json {
                    println!("{}", serde_json::json!({
                        "status": "dry_run",
                        "txid": final_txid.to_string(),
                        "raw_hex": final_hex,
                        "funding_sats": funding_amount,
                        "alice_sats": partial.alice_sats,
                        "bob_sats": sats,
                        "fee_sats": actual_fee,
                    }));
                } else {
                    println!("\n✓ Transaction assembled with Alice's pre-signed witnesses!");
                    println!("  Txid: {}", final_txid);
                    println!("  Channel state saved to: channel_state.json");
                    println!("\nDry run — not broadcasting.");
                    println!("Raw hex:\n{}", final_hex);
                    println!("\nTo broadcast: cargo run -- broadcast --tx-hex {}", final_hex);
                }
            } else {
                if !json { println!("\nBroadcasting to signet..."); }
                match esplora.broadcast_tx(&final_hex) {
                    Ok(txid) => {
                        if json {
                            println!("{}", serde_json::json!({
                                "status": "broadcast",
                                "txid": txid,
                                "funding_sats": funding_amount,
                                "alice_sats": partial.alice_sats,
                                "bob_sats": sats,
                                "fee_sats": actual_fee,
                                "url": format!("https://mutinynet.com/tx/{}", txid),
                                "close_command": format!(
                                    "cargo run -- close --funding-txid {} --funding-vout 0 --funding-sats {}",
                                    txid, funding_amount),
                            }));
                        } else {
                            println!("✓ Broadcast successful!");
                            println!("  Txid: {}", txid);
                            println!("  View: https://mutinynet.com/tx/{}", txid);
                            println!("  Channel state saved to: channel_state.json");
                            println!("\nDual funding channel open!");
                            println!("  Alice: {} sats | Bob: {} sats | Total: {} sats (2-of-2 multisig)",
                                partial.alice_sats, sats, funding_amount);
                            println!("\nTo close the channel cooperatively:");
                            println!("  cargo run -- close");
                            println!("  (reads channel_state.json automatically)");
                        }
                    }
                    Err(e) => {
                        if json {
                            eprintln!("{}", serde_json::json!({"status":"error","error":e.to_string()}));
                        } else {
                            eprintln!("✗ Broadcast failed: {}", e);
                            eprintln!("  Raw hex: {}", final_hex);
                        }
                        std::process::exit(1);
                    }
                }
            }
        }
        Err(e) => { eprintln!("✗ Build failed: {}", e); std::process::exit(1); }
    }
}

#[allow(clippy::too_many_arguments)]
fn cmd_close(
    funding_txid_arg: Option<String>,
    funding_vout_arg: Option<u32>,
    funding_sats_arg: Option<u64>,
    alice_sats_arg: Option<u64>,
    bob_sats_arg: Option<u64>,
    feerate_kw: u32,
    initiator_key: Option<String>,
    responder_key: Option<String>,
    esplora_url: &str,
    dry_run: bool,
    json: bool,
) {
    use lightning_dual_funding::{EsploraClient, build_cooperative_close};

    // Auto-load channel_state.json if any required arg is missing
    let state_file = std::fs::read_to_string("channel_state.json").ok()
        .and_then(|s| serde_json::from_str::<ChannelState>(&s).ok());

    let loaded_from_state = state_file.is_some() && funding_txid_arg.is_none();
    let funding_txid = funding_txid_arg
        .or_else(|| state_file.as_ref().map(|s| s.funding_txid.clone()))
        .unwrap_or_else(|| {
            eprintln!("✗ --funding-txid required (or run bob-fund first to create channel_state.json)");
            std::process::exit(1);
        });
    let funding_vout = funding_vout_arg
        .or_else(|| state_file.as_ref().map(|s| s.funding_vout))
        .unwrap_or(0);
    let funding_sats = funding_sats_arg
        .or_else(|| state_file.as_ref().map(|s| s.funding_amount_sats))
        .unwrap_or_else(|| {
            eprintln!("✗ --funding-sats required (or run bob-fund first to create channel_state.json)");
            std::process::exit(1);
        });

    // Estimate close fee to split between parties
    let close_weight = 500u64; // P2WSH input (~340 wu) + 2 P2WPKH outputs (~128 wu each)
    let close_fee = close_weight * feerate_kw as u64 / 1000;

    let alice_sats = alice_sats_arg
        .or_else(|| state_file.as_ref().map(|s| s.alice_sats.saturating_sub(close_fee / 2)))
        .unwrap_or_else(|| {
            eprintln!("✗ --alice-sats required (or run bob-fund first to create channel_state.json)");
            std::process::exit(1);
        });
    let bob_sats = bob_sats_arg
        .or_else(|| state_file.as_ref().map(|s| s.bob_sats.saturating_sub(close_fee / 2)))
        .unwrap_or_else(|| {
            eprintln!("✗ --bob-sats required (or run bob-fund first to create channel_state.json)");
            std::process::exit(1);
        });

    let init_seed = parse_key(initiator_key, [0x01; 32]);
    let resp_seed = parse_key(responder_key, [0x02; 32]);

    let alice_wallet = lightning_dual_funding::PartyWallet::from_seed(&init_seed, b"initiator")
        .unwrap_or_else(|e| { eprintln!("Alice wallet error: {}", e); std::process::exit(1); });
    let bob_wallet = lightning_dual_funding::PartyWallet::from_seed(&resp_seed, b"responder")
        .unwrap_or_else(|e| { eprintln!("Bob wallet error: {}", e); std::process::exit(1); });

    if !json {
        if loaded_from_state {
            println!("  (loaded from channel_state.json)");
        }
        println!("\n╔════════════════════════════════════════╗");
        println!("║   COOPERATIVE CHANNEL CLOSE            ║");
        println!("╚════════════════════════════════════════╝\n");
        println!("Funding tx:  {}:{}", funding_txid, funding_vout);
        println!("Channel:     {} sats (2-of-2 P2WSH)", funding_sats);
        println!("Alice gets:  {} sats → {}", alice_sats, alice_wallet.address);
        println!("Bob gets:    {} sats → {}", bob_sats, bob_wallet.address);
        println!("Feerate:     {} sat/kw\n", feerate_kw);
        println!("Both Alice and Bob signing closing transaction...");
    }

    match build_cooperative_close(
        &funding_txid, funding_vout, funding_sats,
        &alice_wallet.secret_key, &bob_wallet.secret_key,
        alice_sats, bob_sats,
    ) {
        Ok(close_tx) => {
            if dry_run {
                if json {
                    println!("{}", serde_json::json!({
                        "status": "dry_run",
                        "txid": close_tx.txid,
                        "raw_hex": close_tx.raw_hex,
                        "alice_sats": alice_sats,
                        "bob_sats": bob_sats,
                        "feerate_kw": feerate_kw,
                    }));
                } else {
                    println!("✓ Closing transaction signed by both parties!");
                    println!("  Txid: {}", close_tx.txid);
                    println!("\nDry run — not broadcasting.");
                    println!("Raw hex:\n{}", close_tx.raw_hex);
                    println!("\nTo broadcast: cargo run -- broadcast --tx-hex {}", close_tx.raw_hex);
                }
            } else {
                let esplora = EsploraClient::new(esplora_url);
                match esplora.broadcast_tx(&close_tx.raw_hex) {
                    Ok(txid) => {
                        if json {
                            println!("{}", serde_json::json!({
                                "status": "broadcast",
                                "txid": txid,
                                "alice_sats": alice_sats,
                                "bob_sats": bob_sats,
                                "url": format!("https://mutinynet.com/tx/{}", txid),
                            }));
                        } else {
                            println!("✓ Closing transaction signed by both parties!");
                            println!("  Txid: {}", close_tx.txid);
                            println!("\n✓ Close broadcast successful!");
                            println!("  Txid: {}", txid);
                            println!("  View: https://mutinynet.com/tx/{}", txid);
                            println!("\nChannel closed cooperatively!");
                            println!("  Alice received: {} sats", alice_sats);
                            println!("  Bob received:   {} sats", bob_sats);
                            println!("  The 2-of-2 multisig output is now spent.");
                        }
                    }
                    Err(e) => {
                        if json {
                            eprintln!("{}", serde_json::json!({"status":"error","error": e.to_string()}));
                        } else {
                            eprintln!("✗ Broadcast failed: {}", e);
                            eprintln!("  Raw hex: {}", close_tx.raw_hex);
                        }
                        std::process::exit(1);
                    }
                }
            }
        }
        Err(e) => {
            if json {
                eprintln!("{}", serde_json::json!({"status":"error","error": e.to_string()}));
            } else {
                eprintln!("✗ Close failed: {}", e);
            }
            std::process::exit(1);
        }
    }
}
