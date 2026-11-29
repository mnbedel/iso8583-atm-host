# ISO 8583 ATM Host (Rust)

A modular, asynchronous **ISO 8583 ATM Host / Switch simulator** written in Rust using [Tokio](https://tokio.rs/).

The application accepts TCP connections using 2-byte big-endian length-prefixed framing, parses Message Type Indicators (MTIs) and 64-bit primary bitmaps, decomposes ISO 8583 Processing Codes (DE 3), and dispatches financial and ATM transactions.

It also includes a TCP test client and a unit test suite.

**Repository:** https://github.com/mnbedel/iso8583-atm-host

> **Disclaimer:** This project is an educational simulator with stubbed account, ledger, and HSM logic. It is not connected to a real core banking ledger, payment switch, or Hardware Security Module (HSM). It should not be used in production without full ISO 8583 specification compliance, appropriate cryptographic and PIN security controls, and idempotency guarantees.

---

## Table of Contents

- [Features](#features)
- [Project Structure](#project-structure)
- [Prerequisites](#prerequisites)
- [Quick Start](#quick-start-clone-build-test--run)
- [Running the ATM Host and Test Client in Detail](#running-the-atm-host-and-test-client-in-detail)
- [Supported ISO 8583 Codes](#supported-iso-8583-codes-skeleton)
- [Troubleshooting Common Issues](#troubleshooting-common-issues)
- [Roadmap for Production Hardening](#roadmap-for-production-hardening)
- [License](#license)

---

## Features

- **Asynchronous TCP Communication:** Reads and writes ISO 8583 messages over TCP using standard 2-byte big-endian length-prefixed framing (`u16::to_be_bytes` / `u16::from_be_bytes`).

- **64-Bit Primary Bitmap Codec:** Encodes and decodes field-presence bits (DE 2–64) and serializes/deserializes MTI, bitmap, fixed-width fields, and fallback LLVAR fields.

- **MTI Routing and Response Derivation:** Handles:
  - `0800` – Network Management
  - `0100` – Authorization Request
  - `0200` – Financial Transaction Request
  - `0220` / `0221` – Financial Advice / Repeat
  - `0400` / `0420` / `0421` – Reversal Request / Advice / Repeat

  Maps requests and advices to their corresponding response MTIs.

- **Processing Code (DE 3) Parser:** Decomposes six-digit processing codes into transaction types and account types.

  **Transaction Type (digits 1–2):**
  - Purchase (`00`)
  - Cash Withdrawal (`01`)
  - Purchase with Cashback (`09`)
  - Refund (`20`)
  - Deposit (`21`)
  - Available Funds Inquiry (`30`)
  - Balance Inquiry (`31`)
  - Mini Statement (`38`)
  - Funds Transfer (`40`)
  - Payment (`50`)
  - PIN Change (`90`)
  - PIN Unblock (`91`)

  **Account Type (digits 3–4: From, digits 5–6: To):**
  - Unspecified (`00`)
  - Savings (`10`)
  - Checking (`20`)
  - Credit Facility (`30`)
  - Universal (`40`)

- **Two Executable Binaries:**
  - `iso8583-atm-host`: Asynchronous TCP host server.
  - `client`: Sample TCP client simulating ATM transactions.

- **Unit Tests:** Includes tests for MTI derivation, bitmap encoding/decoding, processing code parsing, and ISO 8583 wire serialization.

---

## Project Structure

```text
iso8583-atm-host/
├── .gitignore
├── Cargo.toml
├── Readme.md
└── src/
    ├── lib.rs                 # Exposes host and iso modules
    ├── main.rs                # Async TCP server entry point
    ├── bin/
    │   └── client.rs          # Sample TCP test client
    ├── iso/
    │   ├── mod.rs             # ISO message and processing-code exports
    │   ├── message.rs         # MTI helpers, bitmap codec, serialization and tests
    │   └── proc_code.rs       # Processing code and account type models
    └── host/
        ├── mod.rs             # AtmHost exports
        └── handlers.rs        # MTI dispatch and transaction handlers
```

---

## Prerequisites

Make sure the following tools are installed before building the project.

### 1. Rust and Cargo

The project uses Rust Edition 2024, which requires Rust 1.85.0 or newer.

Install Rust using [rustup](https://rustup.rs/).

Verify the installation:

```bash
rustc --version
cargo --version
```

### 2. Git

Git is required to clone the repository.

Verify the installation:

```bash
git --version
```

### 3. Internet Access

During the first build, Cargo downloads and compiles Tokio (version 1, with full features) and its dependencies.

Internet access is therefore required for the initial build.

### 4. Available TCP Port

By default, the host listens on:

```text
127.0.0.1:8583
```

Make sure this port is not already being used by another process.

---

## Quick Start (Clone, Build, Test & Run)

### 1. Clone the Repository

Using HTTPS:

```bash
git clone https://github.com/mnbedel/iso8583-atm-host.git
cd iso8583-atm-host
```

Alternatively, using SSH (requires an SSH key configured with GitHub):

```bash
git clone git@github.com:mnbedel/iso8583-atm-host.git
cd iso8583-atm-host
```

### 2. Build Both Binaries

Compile the host server and test client:

```bash
cargo build
```

For an optimized release build:

```bash
cargo build --release
```

### 3. Run Unit Tests

Execute the complete unit test suite:

```bash
cargo test
```

The tests cover:

- MTI response derivation
- Bitmap encoding and decoding
- Processing code parsing
- ISO 8583 wire serialization

### 4. Run the Host and Test Client

You need two terminal windows or tabs.

**Terminal 1 – Start the ATM Host Server**

```bash
cargo run --bin iso8583-atm-host
```

Expected output:

```text
ISO 8583 ATM Host listening on 127.0.0.1:8583
```

**Terminal 2 – Run the Sample ATM Test Client**

```bash
cargo run --bin client
```

Expected output (abbreviated):

```text
Connected to ISO 8583 ATM Host at 127.0.0.1:8583

[CLIENT] Network Echo           | REQ MTI=0800 PROC=990000 STAN=000001 -> RSP MTI=0810 RC=00
[CLIENT] Balance Inquiry        | REQ MTI=0200 PROC=311000 STAN=000002 -> RSP MTI=0210 RC=00
[CLIENT] Cash Withdrawal        | REQ MTI=0200 PROC=011000 STAN=000003 -> RSP MTI=0210 RC=00
...

All test scenarios completed.
```

Meanwhile, Terminal 1 displays incoming requests and outgoing responses:

```text
[NET] ATM/Switch connected: 127.0.0.1:<port>
[REQ] MTI=0800 PROC=990000 STAN=000001 TERM=ATM00001
[RSP] MTI=0810 PROC=990000 RC=00
...
[NET] Disconnected: 127.0.0.1:<port>
```

---

## Running the ATM Host and Test Client in Detail

### What the Host Binary Does

The `iso8583-atm-host` binary is the main TCP server, implemented in `src/main.rs`.

Its responsibilities include:

1. Listens for incoming TCP connections on `127.0.0.1:8583`.
2. Spawns an asynchronous Tokio task for each connected client (`TcpStream`).
3. Reads a 2-byte big-endian length prefix.
4. Reads the exact ISO 8583 payload (1–8192 bytes).
5. Decodes the payload into an `Iso8583Message`.
6. Dispatches the message to `AtmHost::handle_message` in `src/host/handlers.rs`.
7. Encodes the response.
8. Writes the 2-byte big-endian length prefix followed by the response payload.
9. Keeps the TCP connection open and processes additional messages until the client disconnects or a framing/protocol error occurs.

To stop the server, press `Ctrl+C` in Terminal 1.

### What the Client Binary Does

The sample test client is implemented in:

```text
src/bin/client.rs
```

It connects to `127.0.0.1:8583` and executes the following scenarios sequentially:

| # | Scenario | Request MTI | Processing Code | Expected Response MTI | Expected RC |
|---|---|---|---|---|---|
| 1 | Network Echo | `0800` | `990000` | `0810` | `00` |
| 2 | Balance Inquiry | `0200` | `311000` | `0210` | `00` |
| 3 | Cash Withdrawal | `0200` | `011000` | `0210` | `00` |
| 4 | Deposit | `0200` | `212000` | `0210` | `00` |
| 5 | Funds Transfer | `0200` | `401020` | `0210` | `00` |
| 6 | Bill Payment | `0200` | `501000` | `0210` | `00` |
| 7 | PIN Change | `0200` | `901000` | `0210` | `00` |
| 8 | Withdrawal Reversal | `0400` | `011000` | `0410` | `00` |

**Transaction Amounts**

The amounts below are expressed in TL minor units (1 kuruş). Field 4 carries a 12-digit numeric value, and Field 49 uses the ISO 4217 numeric currency code `949` (TRY/TL).

| Scenario | Amount | Minor Units |
|---|---:|---:|
| Cash Withdrawal | `000000020000` TL | 20,000 kuruş (`200.00 TL`) |
| Deposit | `000000050000` TL | 50,000 kuruş (`500.00 TL`) |
| Funds Transfer | `000000015000` TL | 15,000 kuruş (`150.00 TL`) |
| Bill Payment | `000000007550` TL | 7,550 kuruş (`75.50 TL`) |
| Withdrawal Reversal | `000000020000` TL | 20,000 kuruş (`200.00 TL`) |

To add or modify test messages:

1. Open `src/bin/client.rs`.
2. Locate the scenarios vector.
3. Add or modify the transaction definitions.
4. Run the client again:

```bash
cargo run --bin client
```

---

## Supported ISO 8583 Codes (Skeleton)

The following tables describe the MTIs and processing codes currently supported by the simulator.

### 1. Message Type Indicators (MTIs)

| Request / Advice MTI | Purpose | Derived Response MTI |
|---|---|---|
| `0800` | Network Management (sign-on, sign-off, echo, key exchange) | `0810` |
| `0100` | Authorization Request (hold without final posting) | `0110` |
| `0200` | Financial Transaction Request | `0210` |
| `0220` | Financial Advice | `0230` |
| `0221` | Financial Advice Repeat | `0231` |
| `0400` | Reversal Request | `0410` |
| `0420` | Reversal Advice | `0430` |
| `0421` | Reversal Advice Repeat | `0431` |

### 2. Transaction Types (Processing Code Digits 1–2)

The first two digits of DE 3 identify the transaction type.

| Code | Enum Variant | Amount Required? |
|---|---|---|
| `00` | `Purchase` | Yes |
| `01` | `CashWithdrawal` | Yes |
| `09` | `PurchaseWithCashback` | Yes |
| `20` | `Refund` | Yes |
| `21` | `Deposit` | Yes |
| `30` | `AvailableFundsInquiry` | No |
| `31` | `BalanceInquiry` | No |
| `38` | `MiniStatement` | No |
| `40` | `FundsTransfer` | Yes |
| `50` | `Payment` | Yes |
| `90` | `PinChange` | No |
| `91` | `PinUnblock` | No |

### 3. Account Types (Processing Code Digits 3–6)

The remaining four digits of DE 3 identify the source and destination account types.

- Digits 3–4: From Account
- Digits 5–6: To Account

| Code | Enum Variant |
|---|---|
| `00` | `Unspecified` |
| `10` | `Savings` |
| `20` | `Checking` |
| `30` | `CreditFacility` |
| `40` | `Universal` |

**Example:**

```text
Processing Code: 401020

40 -> Funds Transfer
10 -> From Savings Account
20 -> To Checking Account
```

This represents a funds transfer from a savings account to a checking account.

---

## Troubleshooting Common Issues

### 1. Client Fails with Connection Refused

**Possible cause:** The ATM Host server is not running.

**Solution:** Make sure the host server is running in another terminal:

```bash
cargo run --bin iso8583-atm-host
```

Verify that it is listening on `127.0.0.1:8583` before starting the client.

### 2. Host Fails to Bind to 127.0.0.1:8583

Error:

```text
Address already in use
```

**Possible cause:** Another instance of `iso8583-atm-host` or another application is already using port 8583.

**Solution:** Stop the conflicting process before starting the server again.

### 3. Ambiguous Binary Name with Cargo Run

This project defines two executable binaries:

- `iso8583-atm-host`
- `client`

Always specify the binary name explicitly:

```bash
cargo run --bin iso8583-atm-host
```

or:

```bash
cargo run --bin client
```

### 4. Slow First Build or Test Execution

**Possible cause:** Cargo needs to download and compile Tokio and its transitive dependencies.

**Solution:** This is expected during the first build. Subsequent builds and test executions should be significantly faster.

---

## Roadmap for Production Hardening

The following improvements would be required to evolve this educational simulator into a more complete ISO 8583 ATM Host / Switch implementation.

### 1. Declarative Field Table and Secondary Bitmap

- Introduce a declarative ISO 8583 field-definition table.
- Support ISO 8583-1987 and ISO 8583-1993 variants.
- Implement BCD and packed numeric fields.
- Support LLLVAR fields.
- Implement the secondary bitmap (DE 1) and fields 65–128.

### 2. Ledger and Account Integration

- Replace stubbed `AtmHost` handlers with transactional database or core banking integration.
- Implement real account balance inquiries.
- Implement debit and credit operations.
- Support properly formatted Field 54 (Additional Amounts).

### 3. HSM and Cryptographic Controls

- Integrate a Hardware Security Module (HSM).
- Offload PIN block verification and translation to the HSM.
- Implement appropriate card and transaction security checks.
- Ensure sensitive information is handled securely.

### 4. Idempotency and Timeouts

- Implement transaction deduplication to prevent duplicate financial operations.
- Use the following fields as part of the transaction identification strategy:
  - MTI
  - STAN (DE 11)
  - Transmission Date and Time (DE 7)
  - Terminal ID (DE 41)
- Enforce strict network timeouts and service-level agreements (SLAs).
- Handle retries and network failures safely.

---

## License
:)