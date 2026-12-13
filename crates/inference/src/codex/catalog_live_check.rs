//! Explicit, catalog-only verification using an existing account's access token.
use super::*;

#[test]
#[ignore = "requires OUSIA_CATALOG_AUTH_FILE; contacts OpenAI for catalog discovery only"]
fn authenticated_catalog_advertises_astra_and_sol() -> Result<()> {
    let auth_path = std::env::var_os("OUSIA_CATALOG_AUTH_FILE")
        .context("Set OUSIA_CATALOG_AUTH_FILE for explicit catalog verification.")?;
    let auth: Value = serde_json::from_slice(&std::fs::read(auth_path)?)?;
    let access_token = auth["tokens"]["access_token"]
        .as_str()
        .context("The auth file has no access token.")?;
    let account = auth["tokens"]["account_id"]
        .as_str()
        .context("The auth file has no selected account.")?;
    let home = std::env::temp_dir().join(format!("ousia-live-catalog-{}", Uuid::new_v4()));
    std::fs::create_dir_all(home.join("codex"))?;
    // External auth stays in memory. Do not copy/refresh credentials, open the
    // user's thread database, or modify the running app's settings and cache.
    codex_login::auth::login_with_chatgpt_auth_tokens(
        &home.join("codex"),
        access_token,
        account,
        None,
    )?;
    let runtime = crate::async_runtime()?;
    let task_home = home.clone();
    let result = runtime.block_on(runtime.spawn(async move {
        let inference = CodexInference::new(task_home, None);
        let result = timeout(Duration::from_secs(45), async {
            let catalog = inference.refresh_catalog().await;
            if catalog.status != SelectionStatus::Ready {
                return Err(anyhow!(
                    "Authenticated model discovery did not become ready."
                ));
            }
            for id in ["gpt-6.3-astra", "gpt-6.2-astra", "gpt-6.2-sol"] {
                let model = catalog
                    .models
                    .iter()
                    .find(|m| m.model.id == id)
                    .ok_or_else(|| anyhow!("The live catalog does not advertise {id}."))?;
                println!(
                    "Discovered {} with {} reasoning options",
                    model.model.id,
                    model.model.supported_reasoning_efforts.len()
                );
            }
            Ok::<(), anyhow::Error>(())
        })
        .await;
        inference.shutdown().await;
        result?
    }));
    runtime.shutdown_timeout(Duration::from_secs(5));
    std::fs::remove_dir_all(home)?;
    result?
}
