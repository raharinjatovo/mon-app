use app::media::paths::{VIDEOS_DISK, VideoPaths};
use app::models::{User, Video, VideoFactory};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;

const PUBLIC_CACHE: &str = "public, max-age=3600";
const PRIVATE_CACHE: &str = "private, no-store";

/// Crée une vidéo de `author` (l'état — prête, masquée… — vient de `state`) et, quand `with_files`
/// est vrai, écrit sa vidéo (1 000 octets) et son affiche sur le faux disque.
async fn seed(disk: &FakeDisk, author: &User, state: fn() -> VideoFactory, with_files: bool) -> laravel::Result<Video> {
    let video = state().for_(Video::user, author).create().await?;
    if with_files {
        let paths = VideoPaths::for_video(&video.public_id);
        disk.put(&paths.video, "a".repeat(1000)).await?;
        disk.put(&paths.poster, "poster-bytes").await?;
    }
    Ok(video)
}

fn page_url(video: &Video) -> String {
    format!("/videos/{}", video.public_id)
}

fn stream_url(video: &Video) -> String {
    format!("/videos/{}/stream", video.public_id)
}

fn poster_url(video: &Video) -> String {
    format!("/videos/{}/poster", video.public_id)
}

async fn admin() -> laravel::Result<User> {
    User::factory().state(|user, _| user.is_admin(true)).create().await
}

#[laravel::test]
async fn anyone_can_watch_a_ready_video(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(&disk, &author, || Video::factory().ready(), true).await?;

    app.get(page_url(&video))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("video.public_id", video.public_id.to_string())
        .equals("video.status", "ready")
        .equals("video.author.name", author.name.as_str())
        .satisfies("video.stream_url", |url: String| url.ends_with(&stream_url(&video)))
        .satisfies("video.poster_url", |url: String| url.ends_with(&poster_url(&video)));

    app.get(stream_url(&video))
        .await
        .assert_ok()
        .assert_header("content-type", "video/mp4")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", PUBLIC_CACHE);

    app.get(poster_url(&video))
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", PUBLIC_CACHE);

    Ok(())
}

#[laravel::test]
async fn range_requests_return_partial_content(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(&disk, &author, || Video::factory().ready(), true).await?;

    let partial = app.get(stream_url(&video)).header("range", "bytes=0-99").await;
    partial
        .assert_status(206)
        .assert_header("content-range", "bytes 0-99/1000")
        .assert_header("content-length", "100")
        .assert_header("cache-control", PUBLIC_CACHE);
    assert_eq!(partial.text().len(), 100);

    app.get(stream_url(&video))
        .header("range", "bytes=999999999-")
        .await
        .assert_status(416);

    Ok(())
}

#[laravel::test]
async fn processing_hidden_and_deleted_videos_are_404_for_others(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let other = User::factory().create().await?;

    let states: [fn() -> VideoFactory; 3] = [
        || Video::factory(),
        || Video::factory().ready().hidden(),
        || Video::factory().ready().deleted(),
    ];

    for state in states {
        let video = seed(&disk, &author, state, true).await?;

        app.get(page_url(&video)).acting_as(&other).await.assert_not_found();
        app.get(stream_url(&video)).acting_as(&other).await.assert_not_found();
        app.get(poster_url(&video)).acting_as(&other).await.assert_not_found();

        // Un invité n'a pas plus de droits : 404 aussi, jamais une redirection vers /login.
        app.get(page_url(&video)).await.assert_not_found();
        app.get(stream_url(&video)).await.assert_not_found();
        app.get(poster_url(&video)).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn the_author_sees_their_processing_and_failed_video(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let processing = seed(&disk, &author, || Video::factory(), true).await?;
    let failed = seed(&disk, &author, || Video::factory().failed(), true).await?;

    app.get(page_url(&processing))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("video.status", "processing")
        .missing("video.failure_reason");

    app.get(page_url(&failed))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("video.status", "failed")
        .equals("video.failure_reason", "unreadable video");

    // Tant que la vidéo n'est pas prête, il n'y a rien à diffuser, même pour son auteur.
    for video in [&processing, &failed] {
        app.get(stream_url(video)).acting_as(&author).await.assert_not_found();
        app.get(poster_url(video)).acting_as(&author).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn admins_can_see_hidden_videos(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let admin = admin().await?;
    let video = seed(&disk, &author, || Video::factory().ready().hidden(), true).await?;

    app.get(page_url(&video)).acting_as(&admin).await.assert_ok();
    app.get(stream_url(&video))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_header("cache-control", PRIVATE_CACHE);
    app.get(poster_url(&video))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_header("cache-control", PRIVATE_CACHE);

    Ok(())
}

#[laravel::test]
async fn the_author_gets_a_private_cache_header_on_their_hidden_video(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(&disk, &author, || Video::factory().ready().hidden(), true).await?;

    app.get(stream_url(&video))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_header("cache-control", PRIVATE_CACHE);
    app.get(poster_url(&video))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_header("cache-control", PRIVATE_CACHE);

    Ok(())
}

#[laravel::test]
async fn a_deleted_video_is_404_even_for_its_author_and_admins(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let admin = admin().await?;
    let video = seed(&disk, &author, || Video::factory().ready().deleted(), true).await?;

    for viewer in [&author, &admin] {
        app.get(page_url(&video)).acting_as(viewer).await.assert_not_found();
        app.get(stream_url(&video)).acting_as(viewer).await.assert_not_found();
        app.get(poster_url(&video)).acting_as(viewer).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn failure_reason_is_for_the_author_and_admins(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let admin = admin().await?;
    let video = seed(&disk, &author, || Video::factory().failed(), false).await?;

    app.get(page_url(&video))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("video.status", "failed")
        .equals("video.failure_reason", "unreadable video");

    // Un autre membre ne voit même pas la page d'une vidéo en échec : 404, donc rien à divulguer.
    let other = User::factory().create().await?;
    app.get(page_url(&video)).acting_as(&other).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_page_never_exposes_the_author_email(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let viewer = User::factory().create().await?;
    let video = seed(&disk, &author, || Video::factory().ready(), true).await?;

    // Ni dans la ressource, ni dans les props partagées, ni nulle part dans la page.
    app.get(page_url(&video))
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_dont_see(&author.email)
        .assert_inertia()
        .missing("video.author.email")
        .missing("video.user");

    app.get(page_url(&video))
        .await
        .assert_ok()
        .assert_dont_see(&author.email);

    Ok(())
}

#[laravel::test]
async fn unknown_and_malformed_ids_are_404(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(VIDEOS_DISK)?;
    let user = User::factory().create().await?;
    let unknown = "0192f0c0-0000-7000-8000-000000000000";

    for path in [
        format!("/videos/{unknown}"),
        format!("/videos/{unknown}/stream"),
        format!("/videos/{unknown}/poster"),
        "/videos/not-a-uuid".to_string(),
        "/videos/not-a-uuid/stream".to_string(),
        "/videos/12345/poster".to_string(),
    ] {
        app.get(&path).await.assert_not_found();
        app.get(&path).acting_as(&user).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn a_ready_video_whose_files_are_missing_is_404(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(&disk, &author, || Video::factory().ready(), false).await?;

    app.get(stream_url(&video)).await.assert_not_found();
    app.get(poster_url(&video)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn public_stream_and_poster_never_carry_cookies(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let viewer = User::factory().create().await?;
    let video = seed(&disk, &author, || Video::factory().ready(), true).await?;

    // Un cache partagé garde ces réponses : un cookie de session dedans irait à un autre visiteur.
    app.get(stream_url(&video))
        .await
        .assert_header("cache-control", PUBLIC_CACHE)
        .assert_header_missing("set-cookie");
    app.get(stream_url(&video))
        .acting_as(&viewer)
        .await
        .assert_header("cache-control", PUBLIC_CACHE)
        .assert_header_missing("set-cookie");
    app.get(stream_url(&video))
        .header("range", "bytes=0-99")
        .await
        .assert_status(206)
        .assert_header_missing("set-cookie");
    app.get(stream_url(&video))
        .header("range", "bytes=0-99")
        .acting_as(&viewer)
        .await
        .assert_status(206)
        .assert_header_missing("set-cookie");
    app.get(poster_url(&video))
        .await
        .assert_header("cache-control", PUBLIC_CACHE)
        .assert_header_missing("set-cookie");
    app.get(poster_url(&video))
        .acting_as(&viewer)
        .await
        .assert_header("cache-control", PUBLIC_CACHE)
        .assert_header_missing("set-cookie");

    Ok(())
}

#[laravel::test]
async fn ordinary_pages_still_send_their_cookies(app: Application) {
    app.get("/login").await.assert_ok().assert_header_present("set-cookie");
}

#[laravel::test]
async fn a_missing_file_404_is_not_publicly_cacheable(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(&disk, &author, || Video::factory().ready(), false).await?;

    for url in [stream_url(&video), poster_url(&video)] {
        let response = app.get(url).await;
        response.assert_not_found();
        let cache_control = response.header("cache-control").unwrap_or_default();
        assert!(!cache_control.contains("public"), "404 cacheable : {cache_control}");
    }

    Ok(())
}

#[laravel::test]
async fn the_upload_form_is_not_captured_by_the_show_route(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/videos/create").acting_as(&user).await.assert_ok();
    app.get("/videos/create").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_ready_video_page_has_open_graph_tags_in_the_html(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(
        &disk,
        &author,
        || {
            Video::factory()
                .ready()
                .state(|video, _| video.caption("Mon super clip"))
        },
        true,
    )
    .await?;

    // Les robots d'aperçu ne lancent pas JavaScript : les balises doivent être dans le HTML du serveur.
    let page = app.get(page_url(&video)).await;
    page.assert_ok();
    let html = page.text();
    assert!(
        html.contains(r#"property="og:title" content="Mon super clip""#),
        "{html}"
    );
    assert!(html.contains(r#"property="og:type" content="video.other""#), "{html}");
    assert!(
        html.contains(&format!(
            r#"property="og:image" content="http://localhost:8000{}""#,
            poster_url(&video)
        )),
        "{html}"
    );

    page.assert_head()
        .meta("og:title", "Mon super clip")
        .meta("og:type", "video.other")
        .meta("og:image", &format!("http://localhost:8000{}", poster_url(&video)));

    Ok(())
}

#[laravel::test]
async fn a_video_without_caption_uses_the_author_name_as_title(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(
        &disk,
        &author,
        || Video::factory().ready().state(|video, _| video.caption(None::<String>)),
        true,
    )
    .await?;

    app.get(page_url(&video))
        .await
        .assert_ok()
        .assert_head()
        .meta("og:title", &format!("Vidéo de {}", author.name));

    Ok(())
}

#[laravel::test]
async fn open_graph_tags_are_absent_when_the_video_is_not_public(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let states: [fn() -> VideoFactory; 3] = [
        || Video::factory(),
        || Video::factory().ready().hidden(),
        || Video::factory().failed(),
    ];

    for state in states {
        let video = seed(&disk, &author, state, true).await?;
        let page = app.get(page_url(&video)).acting_as(&author).await;
        page.assert_ok();
        assert!(!page.text().contains("og:title"));
        page.assert_head()
            .missing("og:title")
            .missing("og:image")
            .missing("og:type");
    }

    Ok(())
}

#[laravel::test]
async fn a_hostile_caption_is_escaped_in_the_head(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let author = User::factory().create().await?;
    let video = seed(
        &disk,
        &author,
        || {
            Video::factory()
                .ready()
                .state(|video, _| video.caption(r#""><script>alert(1)</script>"#))
        },
        true,
    )
    .await?;

    let page = app.get(page_url(&video)).await;
    page.assert_ok();
    let html = page.text();
    assert!(!html.contains("<script>alert(1)"), "{html}");
    assert!(!html.contains(r#""><script>"#), "{html}");
    assert!(html.contains("og:title"), "{html}");

    Ok(())
}

#[laravel::test]
async fn pages_render_their_inertia_component(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(VIDEOS_DISK)?;
    let user = User::factory().create().await?;
    let video = seed(&disk, &user, || Video::factory().ready(), true).await?;

    app.get(page_url(&video))
        .await
        .assert_inertia()
        .component("videos/Show");
    app.get("/videos/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("videos/Create");

    Ok(())
}
