use std::io;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use iso8583_atm_host::host::AtmHost;
use iso8583_atm_host::iso::Iso8583Message;

async fn handle_client(mut stream: TcpStream, host: Arc<AtmHost>) -> io::Result<()> {
    let peer = stream.peer_addr()?;
    println!("[NET] ATM/Switch connected: {}", peer);

    loop {
        let mut len_buf = [0u8; 2];
        match stream.read_exact(&mut len_buf).await {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                println!("[NET] Disconnected: {}", peer);
                return Ok(());
            }
            Err(e) => return Err(e),
        }

        let msg_len = u16::from_be_bytes(len_buf) as usize;
        if msg_len == 0 || msg_len > 8192 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid ISO frame length: {}", msg_len),
            ));
        }

        let mut payload = vec![0u8; msg_len];
        stream.read_exact(&mut payload).await?;

        let req_msg = Iso8583Message::from_wire_bytes(&payload)?;
        let resp_msg = host.handle_message(req_msg).await;
        let resp_bytes = resp_msg.to_wire_bytes()?;

        let resp_len = u16::try_from(resp_bytes.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Response too large"))?;

        stream.write_all(&resp_len.to_be_bytes()).await?;
        stream.write_all(&resp_bytes).await?;
        stream.flush().await?;
    }
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let bind_addr = "127.0.0.1:8583";
    let listener = TcpListener::bind(bind_addr).await?;
    let host = Arc::new(AtmHost::new());

    println!("ISO 8583 ATM Host listening on {}", bind_addr);

    loop {
        let (socket, _) = listener.accept().await?;
        let host_ref = Arc::clone(&host);
        tokio::spawn(async move {
            if let Err(err) = handle_client(socket, host_ref).await {
                eprintln!("[ERR] Session error: {}", err);
            }
        });
    }
}
