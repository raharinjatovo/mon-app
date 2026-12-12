use laravel::http::UploadedFile;

/// Formulaire d'envoi d'une vidéo (multipart : un fichier et une légende facultative).
///
/// `mimes` regarde les premiers octets du fichier (son contenu), pas le nom ni le type annoncés
/// par le navigateur : un fichier texte renommé `clip.mp4` est refusé. La taille maximale
/// (15 360 Kio) reste sous la limite d'envoi du serveur (16 Mo), voir `docs/lecons`.
#[laravel::input]
#[validate(authenticated)]
pub struct StoreVideo {
    #[validate(required, mimes("video/mp4", "video/quicktime"), max_kilobytes(15360))]
    pub video: UploadedFile,
    #[validate(max_length(300))]
    pub caption: Option<String>,
}
