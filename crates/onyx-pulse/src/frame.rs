use crate::protocol::{MAX_FRAME_SIZE, PulseFrame};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> std::io::Result<Option<PulseFrame>> {
    let mut prefix = [0u8; 4];
    match reader.read_exact(&mut prefix).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_be_bytes(prefix) as usize;
    if len == 0 || len > MAX_FRAME_SIZE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("frame length {len} is outside 1..={MAX_FRAME_SIZE}"),
        ));
    }
    let mut body = vec![0; len];
    reader.read_exact(&mut body).await?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &PulseFrame,
) -> std::io::Result<()> {
    let body = serde_json::to_vec(frame).map_err(std::io::Error::other)?;
    if body.is_empty() || body.len() > MAX_FRAME_SIZE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "outgoing frame exceeds protocol size limit",
        ));
    }
    writer.write_all(&(body.len() as u32).to_be_bytes()).await?;
    writer.write_all(&body).await?;
    writer.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::PulsePayload;
    use std::io::Cursor;

    #[tokio::test]
    async fn rejects_zero_and_oversize_incoming_lengths() {
        let mut zero = Cursor::new(0u32.to_be_bytes().to_vec());
        let error = read_frame(&mut zero).await.unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("frame length 0"));

        let mut oversize = Cursor::new(
            ((MAX_FRAME_SIZE as u32).saturating_add(1))
                .to_be_bytes()
                .to_vec(),
        );
        let error = read_frame(&mut oversize).await.unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("outside"));
    }

    #[tokio::test]
    async fn rejects_oversize_outgoing_frame() {
        let frame = PulseFrame::new(
            "test",
            PulsePayload::Request {
                method: "ping".into(),
                data: serde_json::json!({"padding":"x".repeat(MAX_FRAME_SIZE)}),
            },
            None,
        );
        let mut output = Cursor::new(Vec::new());
        let error = write_frame(&mut output, &frame).await.unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("outgoing frame"));
    }
}
