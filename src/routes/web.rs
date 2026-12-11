use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{dashboard, feed, registrations, sessions, videos};

pub fn routes(route: &mut Router) {
    route.get("/", feed::index);
    route.get("/feed", feed::json);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        route.get("/register", registrations::create);
        route.post("/register", registrations::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard", dashboard::show);
        route.post("/logout", sessions::destroy);

        route.get("/videos/create", videos::create);
        route
            .post("/videos", videos::store)
            .middleware(Throttle::per_hour(10).bucket("video-uploads"));
    });

    // Publiques : la policy décide, et refuse toujours par un 404 (jamais une redirection).
    route.get("/videos/{video:public_id}", videos::show);
    route.get("/videos/{video:public_id}/stream", videos::stream);
    route.get("/videos/{video:public_id}/poster", videos::poster);

    route.fallback(async || laravel::abort(404));
}
