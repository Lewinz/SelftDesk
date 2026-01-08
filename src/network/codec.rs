// 网络数据编解码（长度前缀）
use anyhow::{Context, Result};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::protocol::Packet;

pub async fn read_packet<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<Packet> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let packet = serde_json::from_slice(&buf).context("Failed to decode packet")?;
    Ok(packet)
}

pub async fn write_packet<W: AsyncWriteExt + Unpin>(writer: &mut W, packet: &Packet) -> Result<()> {
    let data = serde_json::to_vec(packet).context("Failed to encode packet")?;
    let len = data.len() as u32;
    writer.write_all(&len.to_be_bytes()).await?;
    writer.write_all(&data).await?;
    Ok(())
}
