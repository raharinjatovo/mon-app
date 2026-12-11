use laravel::auth::policy;

use crate::models::{User, Video};

pub struct VideoPolicy;

#[policy]
impl VideoPolicy {
    /// Qui peut voir la vidéo : tout le monde si elle est publique, sinon son auteur ou un admin.
    /// Une vidéo supprimée n'est vue par personne.
    pub fn view(user: Option<&User>, video: &Video) -> bool {
        if video.deleted_at.is_some() {
            return false;
        }

        video.is_publicly_visible() || user.is_some_and(|user| user.is_admin || user.id == video.user_id)
    }
}
