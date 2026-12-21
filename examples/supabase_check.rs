#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match telei::supabase::Supabase::load()? {
        None => {
            anyhow::bail!(
                "Supabase desativado. Preencha %LOCALAPPDATA%\\Telei\\supabase.env ou informe as duas variáveis do processo."
            )
        }
        Some(api) => api.check().await?,
    }
    println!("O Supabase Auth respondeu à verificação básica (GET /auth/v1/health).");
    println!(
        "Este teste não valida a chave, o acesso a tabelas, as permissões ou as políticas de RLS."
    );
    Ok(())
}
