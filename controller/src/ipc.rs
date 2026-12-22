use anyhow::{Result, ensure};
use serde_json::Value;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{NamedPipeServer, ServerOptions},
    sync::{mpsc, oneshot},
};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::{Authorization::*, *},
    },
    core::w,
};
pub enum Command {
    Request(Value, oneshot::Sender<Value>),
    Open,
    Pause,
    Exit,
    UpdateFinished(Result<Option<String>, String>),
}
pub type Tx = mpsc::Sender<Command>;
pub fn create(session: u32, simulation: bool) -> Result<NamedPipeServer> {
    let name = format!(r"\\.\pipe\GoXlrControlStudio.v1.{session}.{simulation}");
    // Owner Rights only. Disallow remote clients and additional server instances.
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            w!("D:P(A;;GA;;;OW)"),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )?;
        let mut attrs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let server = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(
                name,
                (&mut attrs as *mut SECURITY_ATTRIBUTES).cast(),
            );
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        Ok(server?)
    }
}
async fn exchange(pipe: &mut NamedPipeServer, tx: &Tx) -> Result<()> {
    loop {
        let size = pipe.read_u32_le().await? as usize;
        ensure!(size <= 4 * 1024 * 1024, "Nachricht zu groß");
        let mut bytes = vec![0; size];
        pipe.read_exact(&mut bytes).await?;
        let (req, reply) = oneshot::channel();
        tx.send(Command::Request(serde_json::from_slice(&bytes)?, req))
            .await?;
        let body = serde_json::to_vec(&reply.await?)?;
        pipe.write_u32_le(body.len() as u32).await?;
        pipe.write_all(&body).await?;
    }
}
pub async fn serve(mut pipe: NamedPipeServer, tx: Tx) {
    while pipe.connect().await.is_ok() {
        let _ = exchange(&mut pipe, &tx).await;
        let _ = pipe.disconnect();
    }
}
