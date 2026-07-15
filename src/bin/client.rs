use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

const SERVER_ADDR: &str = "127.0.0.1:7878";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let stream = TcpStream::connect(SERVER_ADDR).await?;
    println!("Connected to server {}.", SERVER_ADDR);
    println!("Type a message and press Enter to send it to the server. Press Ctrl+C to exit.\n");

    let (reader, mut writer) = stream.into_split();
    let mut server_reader = BufReader::new(reader);

    // ورودی کاربر از ترمینال (stdin) هم باید async خوانده شود تا هم‌زمان
    // بتوانیم منتظر ورودی کاربر و پاسخ سرور باشیم.
    let mut stdin = BufReader::new(tokio::io::stdin());

    let mut user_input = String::new();
    let mut server_response = String::new();

    loop {
        user_input.clear();
        print!("> ");
        use std::io::Write;
        std::io::stdout().flush()?;

        tokio::select! {
            // کاربر چیزی توی ترمینال تایپ کرد
            result = stdin.read_line(&mut user_input) => {
                let bytes_read = result?;
                if bytes_read == 0 {
                    break; // ورودی بسته شد (مثلاً Ctrl+D)
                }
                writer.write_all(user_input.as_bytes()).await?;
            }

            // سرور یک پیام جدید فرستاد
            result = server_reader.read_line(&mut server_response) => {
                let bytes_read = result?;
                if bytes_read == 0 {
                    println!("The server closed the connection.");
                    break;
                }
                print!("{}", server_response);
                server_response.clear();
            }
        }
    }

    Ok(())
}
