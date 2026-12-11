use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_renders_the_feed(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Feed")
        .has_count("videos", 0)
        .equals("next_cursor", serde_json::Value::Null);
}
