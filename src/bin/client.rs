use std::io;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use iso8583_atm_host::iso::Iso8583Message;

async fn send_and_receive(
    stream: &mut TcpStream,
    label: &str,
    req: &Iso8583Message,
) -> io::Result<Iso8583Message> {
    let payload = req.to_wire_bytes()?;
    let len = u16::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Request frame too large"))?;

    stream.write_all(&len.to_be_bytes()).await?;
    stream.write_all(&payload).await?;
    stream.flush().await?;

    let mut resp_len_buf = [0u8; 2];
    stream.read_exact(&mut resp_len_buf).await?;
    let resp_len = u16::from_be_bytes(resp_len_buf) as usize;

    let mut resp_buf = vec![0u8; resp_len];
    stream.read_exact(&mut resp_buf).await?;

    let resp = Iso8583Message::from_wire_bytes(&resp_buf)?;
    println!(
        "[CLIENT] {:<22} | REQ MTI={} PROC={} STAN={} -> RSP MTI={} RC={}",
        label,
        req.mti,
        req.get_field(3).unwrap_or("-"),
        req.get_field(11).unwrap_or("-"),
        resp.mti,
        resp.get_field(39).unwrap_or("-")
    );
    Ok(resp)
}

fn build_msg(
    mti: &str,
    proc_code: &str,
    amount_kurus: Option<u64>,
    stan: &str,
    rrn: &str,
    terminal_id: &str,
) -> Iso8583Message {
    let mut msg = Iso8583Message::new(mti);
    msg.set_field(3, proc_code);
    if let Some(kurus) = amount_kurus {
        msg.set_field(4, format!("{:012}", kurus));
    }
    msg.set_field(11, stan);
    msg.set_field(37, rrn);
    msg.set_field(41, terminal_id);
    msg.set_field(49, "949"); // ISO 4217 numeric currency code for TRY/TL
    msg
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let addr = "127.0.0.1:8583";
    let mut stream = TcpStream::connect(addr).await?;
    println!("Connected to ISO 8583 ATM Host at {}", addr);

    let scenarios: Vec<(&str, Iso8583Message)> = vec![
        (
            "Network Echo",
            build_msg("0800", "990000", None, "000001", "000000000001", "ATM00001"),
        ),
        (
            "Balance Inquiry",
            build_msg("0200", "311000", None, "000002", "000000000002", "ATM00001"),
        ),
        (
            "Cash Withdrawal",
            build_msg(
                "0200",
                "011000",
                Some(20000), // 200.00 TL cash withdrawal
                "000003",
                "000000000003",
                "ATM00001",
            ),
        ),
        (
            "Deposit",
            build_msg(
                "0200",
                "212000",
                Some(50000), // 500.00 TL deposit into checking
                "000004",
                "000000000004",
                "ATM00001",
            ),
        ),
        (
            "Funds Transfer",
            build_msg(
                "0200",
                "401020",
                Some(15000), // 150.00 TL transfer savings -> checking
                "000005",
                "000000000005",
                "ATM00001",
            ),
        ),
        (
            "Bill Payment",
            build_msg(
                "0200",
                "501000",
                Some(7550), // 75.50 TL payment
                "000006",
                "000000000006",
                "ATM00001",
            ),
        ),
        (
            "PIN Change",
            build_msg("0200", "901000", None, "000007", "000000000007", "ATM00001"),
        ),
        (
            "Withdrawal Reversal",
            build_msg(
                "0400",
                "011000",
                Some(20000),
                "000003",
                "000000000003",
                "ATM00001",
            ),
        ),
    ];

    for (label, req) in scenarios {
        let _resp = send_and_receive(&mut stream, label, &req).await?;
    }

    println!("All test scenarios completed.");
    Ok(())
}
