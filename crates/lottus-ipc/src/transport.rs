//! Async, 100% safe OS-isolated IPC client and server transport (`Named Pipe` on Windows,
//! `Unix Socket` on Linux) carrying NDJSON envelopes over `tokio::net`.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::watch;

use crate::endpoint::default_ipc_endpoint;
use crate::error::{IpcError, IpcResult};
use crate::protocol::{
    IPC_PROTOCOL_VERSION, IpcErrorPayload, IpcRequest, IpcRequestEnvelope, IpcResponse,
    IpcResponseEnvelope, MAX_NDJSON_LINE_BYTES, decode_ndjson_line, encode_ndjson_line,
};

/// Default per-request client timeout (`5 seconds`).
pub const DEFAULT_CLIENT_TIMEOUT: Duration = Duration::from_secs(5);

static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

/// Async client sending versioned NDJSON requests to `lottusd` over Named Pipe / Unix Socket.
#[derive(Debug, Clone)]
pub struct IpcClient {
    endpoint: String,
    timeout: Duration,
}

impl IpcClient {
    /// Creates an IPC client targeting `endpoint`.
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            timeout: DEFAULT_CLIENT_TIMEOUT,
        }
    }

    /// Creates an IPC client targeting the canonical host endpoint from `LottusPaths`.
    pub fn default_local() -> Self {
        Self::new(default_ipc_endpoint())
    }

    /// Overrides the per-request I/O timeout.
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Returns the configured endpoint path.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Sends one [`IpcRequest`] to `lottusd` and returns the decoded [`IpcResponse`].
    pub async fn send(&self, request: IpcRequest) -> IpcResult<IpcResponse> {
        let req_id = NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed);
        let envelope = IpcRequestEnvelope::new(req_id, request);
        let encoded = encode_ndjson_line(&envelope)?;

        let io_fut = async {
            let mut stream = connect_stream(&self.endpoint).await?;
            stream.write_all(encoded.as_bytes()).await?;
            stream.flush().await?;

            let mut reader = BufReader::new(stream);
            let line = read_bounded_line(&mut reader).await?;
            let resp_env: IpcResponseEnvelope = decode_ndjson_line(&line)?;

            if resp_env.protocol_version != IPC_PROTOCOL_VERSION {
                return Err(IpcError::Protocol(format!(
                    "protocol version mismatch: expected {IPC_PROTOCOL_VERSION}, got {}",
                    resp_env.protocol_version
                )));
            }
            Ok(resp_env.response)
        };

        tokio::time::timeout(self.timeout, io_fut)
            .await
            .map_err(|_| IpcError::Timeout {
                endpoint: self.endpoint.clone(),
            })?
    }
}

/// Bound local IPC server ready to accept concurrent NDJSON connections with zero startup race.
pub struct IpcListener {
    endpoint: String,
    #[cfg(target_os = "windows")]
    first_pipe: tokio::net::windows::named_pipe::NamedPipeServer,
    #[cfg(target_os = "linux")]
    unix_listener: tokio::net::UnixListener,
}

impl IpcListener {
    /// Binds a new local IPC endpoint immediately (`Named Pipe` on Windows, `Unix Socket` on Linux).
    ///
    /// On Linux, creates missing parent directories and cleans up stale orphan socket files safely.
    pub fn bind(endpoint: impl Into<String>) -> IpcResult<Self> {
        let endpoint = endpoint.into();

        #[cfg(target_os = "windows")]
        {
            use tokio::net::windows::named_pipe::ServerOptions;

            let first_pipe = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&endpoint)?;
            Ok(Self {
                endpoint,
                first_pipe,
            })
        }

        #[cfg(target_os = "linux")]
        {
            use std::path::Path;
            use tokio::net::UnixListener;

            let sock_path = Path::new(&endpoint);
            if let Some(parent) = sock_path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
            }
            if sock_path.exists() {
                // Remove stale orphan socket before binding.
                let _ = std::fs::remove_file(sock_path);
            }
            let unix_listener = UnixListener::bind(sock_path)?;
            Ok(Self {
                endpoint,
                unix_listener,
            })
        }
    }

    /// Returns the bound endpoint path.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Accepts concurrent client connections until `shutdown_rx` becomes `true` (via Ctrl+C or `DaemonStop`).
    pub async fn serve<H, Fut>(
        self,
        handler: Arc<H>,
        shutdown_tx: watch::Sender<bool>,
        mut shutdown_rx: watch::Receiver<bool>,
    ) -> IpcResult<()>
    where
        H: Fn(IpcRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = IpcResponse> + Send + 'static,
    {
        #[cfg(target_os = "windows")]
        {
            use tokio::net::windows::named_pipe::ServerOptions;

            let mut current_pipe = self.first_pipe;
            let endpoint = self.endpoint;

            loop {
                if *shutdown_rx.borrow() {
                    break;
                }

                tokio::select! {
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    connect_res = current_pipe.connect() => {
                        connect_res?;
                        let connected = current_pipe;
                        // Create the next pipe instance immediately so concurrent clients never starve.
                        current_pipe = ServerOptions::new().create(&endpoint)?;
                        let h = Arc::clone(&handler);
                        let tx = shutdown_tx.clone();
                        tokio::spawn(async move {
                            let _ = handle_connection(connected, h, tx).await;
                        });
                    }
                }
            }
            Ok(())
        }

        #[cfg(target_os = "linux")]
        {
            let endpoint = self.endpoint;
            let listener = self.unix_listener;

            loop {
                if *shutdown_rx.borrow() {
                    break;
                }

                tokio::select! {
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    accept_res = listener.accept() => {
                        let (stream, _addr) = accept_res?;
                        let h = Arc::clone(&handler);
                        let tx = shutdown_tx.clone();
                        tokio::spawn(async move {
                            let _ = handle_connection(stream, h, tx).await;
                        });
                    }
                }
            }

            let _ = std::fs::remove_file(&endpoint);
            Ok(())
        }
    }
}

async fn handle_connection<S, H, Fut>(
    stream: S,
    handler: Arc<H>,
    shutdown_tx: watch::Sender<bool>,
) -> IpcResult<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
    H: Fn(IpcRequest) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = IpcResponse> + Send + 'static,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);

    loop {
        let line = match read_bounded_line(&mut reader).await {
            Ok(l) => l,
            Err(IpcError::Protocol(ref msg)) if msg == "EOF" => break,
            Err(err) => return Err(err),
        };

        let (request_id, should_stop, response) =
            match decode_ndjson_line::<IpcRequestEnvelope>(&line) {
                Ok(env) if env.protocol_version != IPC_PROTOCOL_VERSION => (
                    env.request_id,
                    false,
                    IpcResponse::Error(IpcErrorPayload {
                        code: "unsupported_protocol".to_owned(),
                        message: format!(
                            "unsupported protocol version {} (expected {IPC_PROTOCOL_VERSION})",
                            env.protocol_version
                        ),
                    }),
                ),
                Ok(env) => {
                    let stop = matches!(env.request, IpcRequest::DaemonStop);
                    let resp = handler(env.request).await;
                    (env.request_id, stop, resp)
                }
                Err(err) => (
                    0,
                    false,
                    IpcResponse::Error(IpcErrorPayload {
                        code: "invalid_request".to_owned(),
                        message: err.to_string(),
                    }),
                ),
            };

        let encoded = encode_ndjson_line(&IpcResponseEnvelope::new(request_id, response))?;
        write_half.write_all(encoded.as_bytes()).await?;
        write_half.flush().await?;

        if should_stop {
            // Signal graceful daemon shutdown AFTER the client response is flushed.
            let _ = shutdown_tx.send(true);
            break;
        }
    }

    Ok(())
}

async fn read_bounded_line<R: AsyncBufReadExt + Unpin>(reader: &mut R) -> IpcResult<String> {
    let mut buf = Vec::with_capacity(256);
    let mut total = 0usize;

    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if total == 0 {
                return Err(IpcError::Protocol("EOF".to_owned()));
            }
            break;
        }

        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if total + take > MAX_NDJSON_LINE_BYTES {
                return Err(IpcError::Protocol(format!(
                    "NDJSON line exceeds {MAX_NDJSON_LINE_BYTES} bytes"
                )));
            }
            buf.extend_from_slice(&available[..take]);
            reader.consume(take);
            break;
        }

        let len = available.len();
        if total + len > MAX_NDJSON_LINE_BYTES {
            return Err(IpcError::Protocol(format!(
                "NDJSON line exceeds {MAX_NDJSON_LINE_BYTES} bytes"
            )));
        }
        buf.extend_from_slice(available);
        total += len;
        reader.consume(len);
    }

    String::from_utf8(buf).map_err(|err| IpcError::Protocol(format!("invalid UTF-8: {err}")))
}

#[cfg(target_os = "windows")]
async fn connect_stream(
    endpoint: &str,
) -> IpcResult<tokio::net::windows::named_pipe::NamedPipeClient> {
    use tokio::net::windows::named_pipe::ClientOptions;

    // ERROR_PIPE_BUSY (231) can happen momentarily while the server creates its next pipe instance.
    const ERROR_PIPE_BUSY: i32 = 231;

    for attempt in 0..25_u32 {
        match ClientOptions::new().open(endpoint) {
            Ok(client) => return Ok(client),
            Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempt < 24 => {
                tokio::time::sleep(Duration::from_millis(10 + u64::from(attempt) * 2)).await;
            }
            Err(err) => {
                return Err(IpcError::DaemonUnavailable {
                    endpoint: endpoint.to_owned(),
                    detail: err.to_string(),
                });
            }
        }
    }

    Err(IpcError::DaemonUnavailable {
        endpoint: endpoint.to_owned(),
        detail: "named pipe remained busy".to_owned(),
    })
}

#[cfg(target_os = "linux")]
async fn connect_stream(endpoint: &str) -> IpcResult<tokio::net::UnixStream> {
    tokio::net::UnixStream::connect(endpoint)
        .await
        .map_err(|err| IpcError::DaemonUnavailable {
            endpoint: endpoint.to_owned(),
            detail: err.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::unique_test_endpoint;

    #[tokio::test]
    async fn real_ipc_server_handles_concurrent_clients_and_graceful_stop() {
        let endpoint = unique_test_endpoint("transport-roundtrip");
        let listener = IpcListener::bind(&endpoint).expect("bind test IPC endpoint");
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let ep_for_handler = endpoint.clone();
        let handler = Arc::new(move |req: IpcRequest| {
            let ep = ep_for_handler.clone();
            async move {
                match req {
                    IpcRequest::Ping => IpcResponse::Pong {
                        version: "0.1.0-test".to_owned(),
                        protocol_version: IPC_PROTOCOL_VERSION,
                        uptime_secs: 5,
                        endpoint: ep,
                    },
                    IpcRequest::DaemonStop => IpcResponse::ShuttingDown {
                        message: "Encerrando servidor de teste.".to_owned(),
                    },
                    _ => IpcResponse::Error(IpcErrorPayload {
                        code: "unsupported".to_owned(),
                        message: "unsupported in unit test".to_owned(),
                    }),
                }
            }
        });

        let server_task = tokio::spawn(listener.serve(handler, shutdown_tx, shutdown_rx));

        // Fire 6 concurrent Ping requests against the live Named Pipe / Unix Socket.
        let mut joins = Vec::new();
        for _ in 0..6 {
            let client = IpcClient::new(&endpoint);
            joins.push(tokio::spawn(
                async move { client.send(IpcRequest::Ping).await },
            ));
        }
        for join in joins {
            let resp = join
                .await
                .expect("client task join")
                .expect("concurrent ping must succeed");
            assert!(matches!(
                resp,
                IpcResponse::Pong {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    ..
                }
            ));
        }

        // Send clean DaemonStop over IPC and verify server task terminates cleanly.
        let stop_resp = IpcClient::new(&endpoint)
            .send(IpcRequest::DaemonStop)
            .await
            .expect("daemon stop request must succeed");
        assert!(matches!(stop_resp, IpcResponse::ShuttingDown { .. }));

        server_task
            .await
            .expect("server task join")
            .expect("server must shut down cleanly");
    }

    #[tokio::test]
    async fn client_returns_daemon_unavailable_when_endpoint_is_offline() {
        let offline_endpoint = unique_test_endpoint("offline-check");
        let err = IpcClient::new(&offline_endpoint)
            .send(IpcRequest::Ping)
            .await
            .expect_err("offline endpoint must fail cleanly");
        assert!(matches!(err, IpcError::DaemonUnavailable { .. }));
    }
}
