use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

// آدرس و پورتی که سرور روی آن گوش می‌دهد. در فازهای بعدی این می‌تواند
// از آرگومان خط فرمان خوانده شود؛ فعلاً برای سادگی ثابت است.
const ADDR: &str = "127.0.0.1:7878";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind(ADDR).await?;
    println!("Server is listening on {}...", ADDR);

    // حلقه‌ی اصلی سرور: به‌ازای هر اتصال جدید، یک تسک async مستقل
    // اجرا می‌شود (tokio::spawn) تا چند کلاینت بتوانند هم‌زمان وصل باشند
    // بدون اینکه اتصال‌ها منتظر همدیگر بمانند.
    loop {
        let (socket, addr) = listener.accept().await?;
        println!(" New client connected: {}", addr);

        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket).await {
                eprintln!("Error communicating with {}: {}", addr, e);
            }
            println!(" Connection with {} closed.", addr);
        });
    }
}

/// در این فاز، سرور فقط هر خطی که از کلاینت می‌گیرد را با یک پیشوند
/// «پاسخ سرور» به همان کلاینت برمی‌گرداند (echo). در فازهای بعدی این
/// تابع با پردازش واقعی پروتکل (ثبت‌نام، پیام، عضویت در گروه و ...)
/// جایگزین می‌شود.
async fn handle_connection(socket: tokio::net::TcpStream) -> std::io::Result<()> {
    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await?;
        if bytes_read == 0 {
            // یعنی کلاینت اتصال را بست
            break;
        }

        let received = line.trim_end();
        println!("Received: {}", received);

        let response = format!("Server response: {}\n", received);
        writer.write_all(response.as_bytes()).await?;
    }

    Ok(())
}
