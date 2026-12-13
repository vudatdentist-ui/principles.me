//! Explicit offline migration command. The web role never runs DDL.
use super::*;
use sha2::{Digest, Sha256};
use std::{error::Error, fs, path::Path};

pub async fn run(mut db: Client, apply: bool) -> std::result::Result<(), Box<dyn Error>> {
    let mut entries =
        fs::read_dir(Path::new("db/migrations"))?.collect::<std::io::Result<Vec<_>>>()?;
    entries.retain(|e| e.path().extension().is_some_and(|s| s == "sql"));
    entries.sort_by_key(|e| e.file_name());
    if entries.is_empty() {
        return Err("no migrations found".into());
    }
    let tx = db.transaction().await?;
    if apply {
        tx.batch_execute("select pg_advisory_xact_lock(hashtext('principles.schema')); create table if not exists schema_migrations(id text primary key,checksum text,applied_at timestamptz not null default now())").await?;
    }
    let applied = tx
        .query("select id,checksum from schema_migrations order by id", &[])
        .await?;
    if applied.len() > entries.len() {
        return Err("database newer than application".into());
    }
    for (i, e) in entries.iter().enumerate() {
        let name = e
            .file_name()
            .into_string()
            .map_err(|_| "invalid file name")?;
        let sql = fs::read_to_string(e.path())?.replace("\r\n", "\n");
        let checksum = format!("{:x}", Sha256::digest(sql.as_bytes()));
        if let Some(row) = applied.get(i) {
            if row.get::<_, &str>(0) != name
                || row.get::<_, Option<&str>>(1) != Some(checksum.as_str())
            {
                return Err(format!("schema mismatch at {name}").into());
            }
        } else if apply {
            tx.batch_execute(&sql).await?;
            tx.execute(
                "insert into schema_migrations(id,checksum) values($1,$2)",
                &[&name, &checksum],
            )
            .await?;
        } else {
            return Err(format!("pending migration {name}").into());
        }
    }
    tx.commit().await?;
    println!("Verified {} migration checksums", entries.len());
    Ok(())
}
