use async_trait::async_trait;
use libunftp::ServerBuilder;
use std::{path::PathBuf, sync::Arc};
use unftp_core::auth::{AuthenticationError, Authenticator, Credentials, Principal};
use unftp_sbe_fs::Filesystem;

struct Pin(String);
impl std::fmt::Debug for Pin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pin")
    }
}

#[async_trait]
impl Authenticator for Pin {
    async fn authenticate(
        &self,
        user: &str,
        credentials: &Credentials,
    ) -> Result<Principal, AuthenticationError> {
        if credentials.password.as_ref() != Some(&self.0) {
            return Err(AuthenticationError::BadPassword);
        }
        Ok(Principal {
            username: user.into(),
        })
    }
}

pub fn run(dir: PathBuf, port: u16, pin: Option<String>) -> crate::Result<()> {
    Filesystem::new(&dir)?;
    tokio::runtime::Runtime::new()?.block_on(async move {
        // libunftp requires an infallible factory for each session.
        let mut builder = ServerBuilder::new(Box::new(move || {
            Filesystem::new(&dir).expect("FTP root became unavailable")
        }))
        .passive_ports(50000..=50050);
        if let Some(value) = pin {
            builder = builder.authenticator(Arc::new(Pin(value)));
        }
        builder.build()?.listen(format!("0.0.0.0:{port}")).await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pin_required_even_for_anonymous() -> std::io::Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .build()?
            .block_on(async {
                let auth = Pin("4321".into());
                assert!(
                    auth.authenticate("anonymous", &"wrong".into())
                        .await
                        .is_err()
                );
                assert!(auth.authenticate("anonymous", &"4321".into()).await.is_ok());
            });
        Ok(())
    }
}
