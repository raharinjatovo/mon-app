//! Quotas d'envoi par utilisateur : octets stockés et nombre d'envois sur 24 heures.

use laravel::db::{self, col};
use laravel::time::{Dates, ToSpan};

/// Espace maximal par utilisateur : 500 Mo = 500 x 1024 x 1024 octets (un total égal est accepté).
pub const STORAGE_LIMIT_BYTES: u64 = 524_288_000;

/// Nombre maximal d'envois (réussis ou non) sur les dernières 24 heures.
pub const DAILY_UPLOAD_LIMIT: u64 = 20;

/// Octets occupés par les vidéos de l'utilisateur dont les fichiers existent encore :
/// ni `failed` (envoi brut supprimé), ni purgées.
pub async fn bytes_used(user_id: u64) -> laravel::Result<u64> {
    let total: Option<i64> = db::table("videos")
        .filter(col("user_id").eq(user_id as i64))
        .filter(col("status").ne("failed"))
        .filter(col("purged_at").is_null())
        .sum("size_bytes")
        .await?;

    Ok(total.unwrap_or(0).max(0) as u64)
}

/// Nombre de lignes créées par l'utilisateur dans les dernières 24 heures, quel que soit leur état.
pub async fn uploads_last_24h(user_id: u64) -> laravel::Result<u64> {
    let since = laravel::now().minus(24.hours()).timestamp();

    db::table("videos")
        .filter(col("user_id").eq(user_id as i64))
        .filter(col("created_at").gt(since))
        .count()
        .await
}
