//! Le fil de vidéos : quelles vidéos le public peut voir, et comment on les parcourt par curseur.

use laravel::db::Condition;
use laravel::pagination::CursorPaginator;

use crate::models::{Video, VideoStatus};

/// Nombre de vidéos par page du fil.
pub const FEED_PAGE_SIZE: usize = 10;

/// La condition SQL « visible par tout le monde » : prête, ni masquée ni supprimée.
/// Écrite une seule fois ici : le fil « abonnements » et les profils la réutiliseront.
pub fn visible() -> Condition {
    Video::status.eq(VideoStatus::Ready) & Video::hidden_at.is_null() & Video::deleted_at.is_null()
}

/// Une page du fil « Récents » : les plus récentes d'abord, l'auteur préchargé (une seule requête
/// pour tous les auteurs de la page). Un curseur illisible donne la première page.
pub async fn recent(cursor: Option<String>) -> laravel::Result<CursorPaginator<Video>> {
    Video::query()
        .filter(visible())
        .with(Video::user)
        .order_by(Video::created_at.desc())
        .order_by(Video::id.desc())
        .cursor_paginate(FEED_PAGE_SIZE as u64)
        .cursor(cursor)
        .await
}
