//! Bound a single request or reply using the negotiated substream EOF.
use async_trait::async_trait;
use futures::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use libp2p::{StreamProtocol, request_response};
use lotsofus_core::sync::{REQUEST_MAX, RESPONSE_MAX};
use std::io;

/// Raw byte transport. The shared core handles all packet semantics.
#[derive(Clone, Default)]
pub(crate) struct Codec;

/// Read one extra byte to detect oversize messages without accepting a prefix.
/// Consume `stream` up to `limit` bytes and return a nonempty frame or an I/O error.
async fn read<T: AsyncRead + Unpin>(stream: &mut T, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    stream
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .await?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

/// Let request-response close the write half after each complete packet.
#[async_trait]
impl request_response::Codec for Codec {
    /// Negotiated sync version.
    type Protocol = StreamProtocol;
    /// One inventory or single-block request.
    type Request = Vec<u8>;
    /// One page, signed block, or explicit missing response.
    type Response = Vec<u8>;

    /// Limit queries before decoding their opcode.
    /// Read request bytes from `io` for the negotiated protocol and return the frame or an I/O error.
    async fn read_request<T: AsyncRead + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
    ) -> io::Result<Vec<u8>> {
        read(io, REQUEST_MAX).await
    }
    /// Bound incoming blocks even when a peer never sends EOF.
    /// Read response bytes from `io` for the negotiated protocol and return the frame or an I/O error.
    async fn read_response<T: AsyncRead + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
    ) -> io::Result<Vec<u8>> {
        read(io, RESPONSE_MAX).await
    }
    /// Send the canonical query without application-level framing.
    /// Write request `bytes` to `io` for the negotiated protocol and resolve with the I/O result.
    async fn write_request<T: AsyncWrite + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
        bytes: Vec<u8>,
    ) -> io::Result<()> {
        io.write_all(&bytes).await
    }
    /// Preserve the exact signed bytes in a block response.
    /// Write response `bytes` to `io` for the negotiated protocol and resolve with the I/O result.
    async fn write_response<T: AsyncWrite + Unpin + Send>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
        bytes: Vec<u8>,
    ) -> io::Result<()> {
        io.write_all(&bytes).await
    }
}

/// Check network framing boundaries without real sockets.
#[cfg(test)]
mod tests {
    use super::*;
    /// Empty and oversized inputs fail even when their first bytes look valid.
    /// Return success after the assertions or propagate a process I/O error.
    #[tokio::test]
    async fn bound_reader() -> io::Result<()> {
        for limit in [REQUEST_MAX, RESPONSE_MAX] {
            assert!(read(&mut &[][..], limit).await.is_err());
            assert!(read(&mut &vec![0; limit + 1][..], limit).await.is_err());
            assert_eq!(read(&mut &vec![0; limit][..], limit).await?.len(), limit);
        }
        Ok(())
    }
}
